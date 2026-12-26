use engine::{
    database::{self, Connection},
    query, scan,
};
use serde_json::json;
use std::{fs, sync::atomic::AtomicU8};
fn db() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    database::init(&db).unwrap();
    db.execute(
        "insert into scans(id,root,started,status,total,free) values(1,'test',0,'Running',0,0)",
        [],
    )
    .unwrap();
    db
}
#[test]
fn protected_files_remain_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("Downloads");
    fs::create_dir(&p).unwrap();
    for name in [
        ".env",
        "client.pem",
        "photo.jpg",
        "notes.pdf",
        "backup.sqlite",
    ] {
        fs::write(p.join(name), b"preserve").unwrap();
    }
    let mut db = db();
    scan::run(
        &mut db,
        1,
        dir.path(),
        &json!({}),
        &AtomicU8::new(0),
        |_| {},
    )
    .unwrap();
    let results = query::query(&db, &json!({"scan":1,"view":"files"})).unwrap();
    let rows = results["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 5);
    for r in rows {
        assert_eq!(r["risk"], "Protected", "{r}");
        assert_eq!(fs::read(r["path"].as_str().unwrap()).unwrap(), b"preserve");
    }
    let v = query::query(&db, &json!({"scan":1,"view":"summary"})).unwrap();
    assert_eq!(v["potential"], 0);
}

#[test]
fn recovery_keeps_committed_rows_and_excludes_uncommitted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("index.db");
    {
        let db = database::connect(&path).unwrap();
        database::init(&db).unwrap();
        db.execute_batch(
            "insert into scans(id,root,started,status,total,free) values(1,'test',0,'Running',0,0);
 insert into entries(scan,id,dir,bytes) values(1,1,0,31);
 begin;insert into entries(scan,id,dir,bytes) values(1,2,0,68);",
        )
        .unwrap();
    }
    let db = database::connect(&path).unwrap();
    database::init(&db).unwrap();
    database::finish(&db, 1, "Partial", 3).unwrap();
    let s = &database::history(&db).unwrap()[0];
    assert_eq!(s["status"], "Partial");
    assert_eq!(s["bytes"], 31);
    assert_eq!(s["files"], 1);
}
#[test]
fn corrupt_file_is_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid.db");
    fs::write(&path, b"invalid data for a database").unwrap();
    assert!(database::connect(&path)
        .and_then(|db| database::init(&db))
        .is_err());
    assert_eq!(fs::read(&path).unwrap(), b"invalid data for a database");
}
#[test]
fn empty_and_long_directories() {
    let dir = tempfile::tempdir().unwrap();
    let mut path = dir.path().join("فارغ");
    for _ in 0..24 {
        path = path.join("deeply-nested")
    }
    fs::create_dir_all(&path).unwrap();
    let mut db = db();
    scan::run(
        &mut db,
        1,
        dir.path(),
        &json!({"mode":"Quick"}),
        &AtomicU8::new(0),
        |_| {},
    )
    .unwrap();
    database::finish(&db, 1, "Complete", 3).unwrap();
    let s = &database::history(&db).unwrap()[0];
    assert_eq!(s["errors"], 0);
    assert_eq!(s["folders"], 26);
    assert_eq!(s["files"], 0);
}
