use engine::{cleanup, database, scan};
use serde_json::json;
use std::{fs, sync::atomic::AtomicU8};
#[test]
fn validate_only_no_deletion() {
    for mode in ["Quick", "Standard", "Deep"] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let folder = root.join("old-cache");
        fs::create_dir(&folder).unwrap();
        let file = folder.join("unused.tmp");
        fs::write(&file, b"before").unwrap();
        let mut db = database::Connection::open_in_memory().unwrap();
        database::init(&db).unwrap();
        db.execute(
            "INSERT INTO scans(id,root,status) VALUES(1,?,'Running')",
            [root.to_string_lossy()],
        )
        .unwrap();
        scan::run(
            &mut db,
            1,
            root,
            &json!({"mode":mode}),
            &AtomicU8::new(0),
            |_| {},
        )
        .unwrap();
        let app = root.join("private");
        let check = |ids: &[i64]| cleanup::validate_selection(&db, 1, ids, &app);
        assert!(check(&[2]).is_err());
        database::finish(&db, 1, "Complete", 5).unwrap();
        assert!(check(&[1]).is_err());
        assert_eq!(check(&[2]).unwrap(), vec![folder.clone()]);
        assert_eq!(check(&[3]).unwrap(), vec![file.clone()]);
        assert!(check(&[2, 3]).is_err());
        fs::write(folder.join("new.tmp"), b"new").unwrap();
        assert!(check(&[2]).is_err());
        fs::write(&file, b"changed!").unwrap();
        assert!(check(&[3]).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"changed!");
    }
}
