#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod find;
mod recycle;
mod reporting;
mod windows;
use engine::{
    database::{self, params, Connection},
    duplicates as hashing, query as search, scan,
};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering::SeqCst},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

type Reply<T> = Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
struct Store {
    path: PathBuf,
    control: AtomicU8,
    _lock: std::fs::File,
}
impl Store {
    fn open(&self) -> Reply<Connection> {
        database::connect(&self.path).map_err(err)
    }
}
fn settings(db: &Connection) -> Reply<Value> {
    let data: String = db
        .query_row(
            "select coalesce((select data from settings where id=1),'{}')",
            [],
            |r| r.get(0),
        )
        .map_err(err)?;
    serde_json::from_str(&data).map_err(err)
}
#[tauri::command]
async fn overview(app: AppHandle) -> Reply<Value> {
    let db = app.state::<Store>().open()?;
    Ok(
        json!({"settings":settings(&db)?,"scans":database::history(&db).map_err(err)?,"drives":windows::volumes()}),
    )
}
#[tauri::command]
async fn save(app: AppHandle, data: Value) -> Reply<()> {
    let db = app.state::<Store>().open()?;
    db.execute("replace into settings values(1,?1)", [data.to_string()])
        .map_err(err)?;
    Ok(())
}
#[tauri::command]
async fn clear(app: AppHandle) -> Reply<()> {
    exclusive(app, |app| {
        let db = app.state::<Store>().open()?;
        db.execute("delete from scans", []).map_err(err)?;
        db.execute_batch("pragma wal_checkpoint(truncate); vacuum;")
            .map_err(err)
    })
    .await
}
#[tauri::command]
async fn query(app: AppHandle, req: Value) -> Reply<Value> {
    tokio::task::spawn_blocking(move || search::query(&app.state::<Store>().open()?, &req))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn reveal(app: AppHandle, scan: i64, id: i64) -> Reply<()> {
    let db = app.state::<Store>().open()?;
    let s: String = db
        .query_row(
            "select path from entries where scan=?1 and id=?2",
            params![scan, id],
            |r| r.get(0),
        )
        .map_err(err)?;
    windows::select(&s)
}
#[tauri::command]
async fn report(app: AppHandle, scan: i64) -> Reply<()> {
    tokio::task::spawn_blocking(move || {
        let file = app
            .dialog()
            .file()
            .add_filter("CSV", &["csv"])
            .set_file_name(format!("Lousin-{scan}.csv"))
            .blocking_save_file()
            .ok_or("Cancelled")?;
        reporting::export(
            &app.state::<Store>().open()?,
            scan,
            &file.into_path().map_err(err)?,
        )
        .map_err(err)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn pick(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()?
        .into_path()
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
}
#[tauri::command]
fn control(app: AppHandle, mode: u8) -> Reply<()> {
    if mode > 2 {
        return Err("Invalid mode".into());
    }
    app.state::<Store>()
        .control
        .try_update(SeqCst, SeqCst, |c| (c < 2).then_some(mode))
        .map_err(|_| "Job finished")?;
    Ok(())
}
async fn exclusive(
    app: AppHandle,
    f: impl FnOnce(&AppHandle) -> Reply<()> + Send + 'static,
) -> Reply<()> {
    let state = app.state::<Store>();
    state
        .control
        .compare_exchange(3, 0, SeqCst, SeqCst)
        .map_err(|_| "A job is already active")?;
    let handle = app.clone();
    let result = tokio::task::spawn_blocking(move || f(&handle)).await;
    state.control.store(3, SeqCst);
    let error = result.map_err(err).and_then(|x| x);
    let _ = app.emit("finished", error.as_ref().err());
    error
}
#[tauri::command]
async fn duplicates(app: AppHandle, scan: i64, req: Value) -> Reply<()> {
    exclusive(app, move |a| {
        let state = a.state::<Store>();
        let _ = a.emit("progress", json!({"current":"…","files":0}));
        hashing::run(&mut state.open()?, scan, &req, &state.control, |v| {
            let _ = a.emit("progress", v);
        })
    })
    .await
}
#[tauri::command]
async fn analyze(app: AppHandle, root: String, mut options: Value) -> Reply<()> {
    exclusive(app, move |a| {
        windows::validate(&root)?;
        let path = Path::new(&root);
        if !path.is_dir() {
            return Err("Folder unavailable".into());
        }
        let state = a.state::<Store>();
        let data = state.path.parent().ok_or("Invalid data directory")?;
        if path.starts_with(data) {
            return Err("Choose a folder outside the app index".into());
        }
        if windows::capacity(&data.to_string_lossy()).0 < 256 * 1024 * 1024 {
            return Err("Less than 256 MiB free for the index".into());
        }
        options["exclusions"] = json!(format!(
            "{}\n{}",
            options["exclusions"].as_str().unwrap_or(""),
            data.display()
        ));
        let mut db = state.open()?;
        let (free, total) = windows::capacity(&root);
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(err)?
            .as_secs();
        db.execute(
            "insert into scans(root,started,status,free,total) values(?1,?2,'Running',?3,?4)",
            params![root, started, free, total],
        )
        .map_err(err)?;
        let id = db.last_insert_rowid();
        let _ = a.emit("started", id);
        let result = scan::run(&mut db, id, path, &options, &state.control, |v| {
            if windows::capacity(&data.to_string_lossy()).0 < 128 * 1024 * 1024 {
                state.control.store(2, SeqCst);
            }
            let _ = a.emit("progress", v);
        });
        let status = if result.is_err() {
            "Failed"
        } else if state.control.load(SeqCst) == 2 {
            "Partial"
        } else {
            "Complete"
        };
        database::finish(&db, id, status, options["retention"].as_i64().unwrap_or(5))
            .map_err(err)?;
        result
    })
    .await
}
fn main() {
    tauri::Builder::default()
        .manage(find::Finder::default())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let lock = std::fs::File::create(dir.join("instance.lock"))?;
            lock.try_lock()?;
            let path = dir.join("history.sqlite");
            let db = database::connect(&path)?;
            database::init(&db)?;
            for s in database::history(&db)? {
                if s["status"] == "Running" {
                    database::finish(&db, s["id"].as_i64().unwrap(), "Partial", 100)?;
                }
            }
            app.manage(Store {
                path,
                control: AtomicU8::new(3),
                _lock: lock,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            overview,
            save,
            clear,
            query,
            reveal,
            report,
            pick,
            control,
            duplicates,
            analyze,
            recycle::recycle,
            recycle::temporary_locations,
            find::cancel_find,
            find::index_names,
            find::find_names,
            find::reveal_name,
            windows::system
        ])
        .run(tauri::generate_context!())
        .expect("Unable to start Lousin Disk");
}
