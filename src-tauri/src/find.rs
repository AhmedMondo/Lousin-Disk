use super::{err, windows, AppHandle, Emitter, Manager, Reply, Store};
use engine::find::{build, Index};
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{atomic::Ordering, Mutex},
};

#[derive(Default)]
pub struct Finder {
    index: Mutex<Index>,
    cancel: std::sync::atomic::AtomicU8,
    busy: std::sync::atomic::AtomicBool,
}
#[tauri::command]
pub fn cancel_find(app: AppHandle) {
    app.state::<Finder>().cancel.store(2, Ordering::SeqCst)
}
#[tauri::command]
pub async fn index_names(app: AppHandle, root: String, mut options: Value) -> Reply<Value> {
    let finder = app.state::<Finder>();
    if finder.busy.swap(true, Ordering::SeqCst) {
        return Err("Already indexing".into());
    }
    finder.cancel.store(0, Ordering::SeqCst);
    let handle = app.clone();
    let result = tokio::task::spawn_blocking(move || {
        windows::validate(&root)?;
        let state = handle.state::<Finder>();
        let store = handle.state::<Store>();
        options["exclusions"] = json!(format!(
            "{}\n{}",
            options["exclusions"].as_str().unwrap_or(""),
            store.path.parent().unwrap().display()
        ));
        let index = build(Path::new(&root), &options, &state.cancel, |n| {
            let _ = handle.emit("indexed", n);
        })?;
        let stats = index.stats();
        *state.index.lock().map_err(err)? = index;
        Ok(stats)
    })
    .await;
    finder.busy.store(false, Ordering::SeqCst);
    result.map_err(err)?
}
#[tauri::command]
pub async fn find_names(app: AppHandle, q: String) -> Reply<Value> {
    tokio::task::spawn_blocking(move || {
        let finder = app.state::<Finder>();
        let index = finder.index.lock().map_err(err)?;
        Ok(json!({"stats":index.stats(),"result":index.search(&q)}))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
pub async fn reveal_name(app: AppHandle, id: usize, expected: String) -> Reply<()> {
    let path = app
        .state::<Finder>()
        .index
        .lock()
        .map_err(err)?
        .path(id)
        .ok_or("Rebuild index")?;
    if path != Path::new(&expected) {
        return Err("Index changed".into());
    }
    windows::select(&expected)
}
