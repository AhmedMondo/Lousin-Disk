//! cargo run --release -p engine --example benchmark -- 1000 0 Standard
//! Opt-in fixture in the working directory. The optional sparse file measures
//! logical accounting only. No pre-existing user files are enumerated.
use engine::{database, query, scan};
use serde_json::json;
use std::{
    env, fs, io,
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::Path,
    ptr::{null, null_mut},
    sync::atomic::AtomicU8,
    time::Instant,
};
use windows_sys::Win32::{
    Storage::FileSystem::GetDiskFreeSpaceExW,
    System::{Ioctl::FSCTL_SET_SPARSE, IO::DeviceIoControl},
};

fn sparse_file(path: &Path, len: u64) -> io::Result<()> {
    let file = fs::File::create_new(path)?;
    let mut returned = 0;
    // SAFETY: the live file owns a writable synchronous handle, the control
    // accepts no input/output buffers and returned is valid for this call.
    if unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_SET_SPARSE,
            null(),
            0,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // Never extend an ordinary file as a fallback on unsupported volumes.
    file.set_len(len)
}

fn available(path: &Path) -> io::Result<u64> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: wide is terminated and free remains writable throughout the call.
    if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, null_mut(), null_mut()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(free)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let count: u64 = args.next().unwrap_or_else(|| "1000".into()).parse()?;
    let sparse: u64 = args.next().unwrap_or_else(|| "0".into()).parse()?;
    let mode = args.next().unwrap_or_else(|| "Standard".into());
    if count > 10_000_000
        || sparse > 4_000_000_000_000
        || !matches!(mode.as_str(), "Quick" | "Standard" | "Deep")
        || args.next().is_some()
    {
        return Err(
            "Expected count 0..10000000, sparse bytes 0..4000000000000 and Quick|Standard|Deep"
                .into(),
        );
    }
    let work = tempfile::tempdir_in(env::current_dir()?)?;
    if available(work.path())? < 1_073_741_824 + count * 8192 {
        return Err("Insufficient headroom. Allow 1 GiB plus 8 KiB per generated file.".into());
    }
    let root = work.path().join("fixture");
    fs::create_dir(&root)?;
    if sparse > 0 {
        sparse_file(&root.join("logical.vhdx"), sparse)?;
    }
    let project = root.join("تجربة");
    fs::create_dir(&project)?;
    fs::write(project.join("package.json"), b"{}")?;
    let buckets = [
        project.join("node_modules"),
        root.join("SteamLibrary/steamapps/common/Fixture/data"),
        root.join("Downloads"),
        project.join("src").join("nested/".repeat(32)),
    ];
    let mut directory = root.clone();
    for i in 0..count {
        if i % 250 == 0 {
            directory = buckets[(i / 250 % 4) as usize].join(i.to_string());
            fs::create_dir_all(&directory)?;
        }
        fs::write(directory.join(format!("file{i}.js")), i.to_le_bytes())?;
    }
    let mut db = database::connect(&work.path().join("index.sqlite"))?;
    database::init(&db)?;
    db.execute("INSERT INTO scans(id,root,started,status,free,total) VALUES(1,?,unixepoch(),'Running',0,0)", [root.to_string_lossy()])?;
    let start = Instant::now();
    scan::run(
        &mut db,
        1,
        &root,
        &json!({"mode":mode}),
        &AtomicU8::new(0),
        |_| {},
    )?;
    database::finish(&db, 1, "Complete", 1)?;
    let elapsed = start.elapsed().as_secs_f64();
    let snapshot = &database::history(&db)?[0];
    let files = count + 1 + u64::from(sparse != 0);
    let logical = sparse + 2 + count * 8;
    if snapshot["files"] != files || snapshot["bytes"] != logical || snapshot["errors"] != 0 {
        return Err(format!("Unexpected scan totals: {snapshot}").into());
    }
    let timed = |view: &str| -> Result<f64, String> {
        let start = Instant::now();
        let result = query::query(&db, &json!({"scan":1,"view":view,"limit":100}))?;
        if result["rows"].as_array().is_none_or(Vec::is_empty) {
            return Err("Query unexpectedly returned no rows".into());
        }
        Ok(start.elapsed().as_secs_f64() * 1000.0)
    };
    let build_start = Instant::now();
    let names = engine::find::build(&root, &json!({}), &AtomicU8::new(0), |_| {})?;
    let index_ms = build_start.elapsed().as_secs_f64() * 1000.;
    let lookup = names.search("package.json");
    assert_eq!(lookup["rows"].as_array().unwrap().len(), 1);
    let q = json!({"scan":1,"view":"all","q":"package.json"});
    let query_start = Instant::now();
    assert_eq!(query::query(&db, &q)?["rows"].as_array().unwrap().len(), 1);
    let indexed_ms = query_start.elapsed().as_secs_f64() * 1000.;
    let baseline_start = Instant::now();
    let old_count:i64=db.query_row("SELECT COUNT(*) FROM (SELECT * FROM entries NOT INDEXED WHERE scan=1 AND name LIKE '%package.json%' ORDER BY bytes DESC,id DESC LIMIT 101)",[],|r|r.get(0))?;
    assert_eq!(old_count, 1);
    let baseline_ms = baseline_start.elapsed().as_secs_f64() * 1000.;
    let top_ms = timed("files")?;
    let grouped_ms = timed("groups")?;
    println!(
        "{}",
        json!({"mode":mode,"files":files,"folders":snapshot["folders"],"logical_bytes":logical,
        "sparse_bytes":sparse,"scan_and_finish_seconds":elapsed,"files_per_second":files as f64/elapsed,
        "name_index_ms":index_ms,"name_lookup_ms":lookup["ms"],"snapshot_search_ms":indexed_ms,"full_table_ms":baseline_ms,"top_100_ms":top_ms,"categories_ms":grouped_ms})
    );
    drop(db);
    work.close()?;
    Ok(())
}
