use rusqlite::Result;
pub use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

pub fn connect(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(12))?;
    db.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA synchronous=NORMAL; PRAGMA cache_size=-16384; PRAGMA mmap_size=268435456;",
    )?;
    Ok(db)
}
pub fn init(db: &Connection) -> Result<()> {
    if db.query_row("pragma user_version", [], |r| r.get::<_, i32>(0))? > 1 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    db.execute_batch("PRAGMA journal_mode=WAL;
 BEGIN IMMEDIATE;
 CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY,data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS scans(id INTEGER PRIMARY KEY AUTOINCREMENT,root TEXT,started INTEGER,status TEXT,files INTEGER DEFAULT 0,folders INTEGER DEFAULT 0,bytes INTEGER DEFAULT 0,errors INTEGER DEFAULT 0,free INTEGER,total INTEGER);
 CREATE TABLE IF NOT EXISTS entries(scan INTEGER REFERENCES scans ON DELETE CASCADE,id INTEGER,parent INTEGER,path TEXT,name TEXT,dir INTEGER,bytes INTEGER,allocated INTEGER,modified INTEGER,created INTEGER,attrs INTEGER,ext TEXT,category TEXT,owner TEXT,kind TEXT,reason TEXT,confidence INTEGER,part TEXT,identity TEXT,primary key(scan,id)) WITHOUT ROWID;
 CREATE TABLE IF NOT EXISTS errors(scan INTEGER REFERENCES scans ON DELETE CASCADE,path TEXT,message TEXT);
 CREATE TABLE IF NOT EXISTS dupes(scan INTEGER REFERENCES scans ON DELETE CASCADE,id INTEGER,hash TEXT,primary key(scan,id)) WITHOUT ROWID;
 CREATE INDEX IF NOT EXISTS by_error ON errors(scan);
 CREATE INDEX IF NOT EXISTS by_hash ON dupes(scan,hash);
 CREATE INDEX IF NOT EXISTS by_size ON entries(scan,dir,bytes);
 CREATE INDEX IF NOT EXISTS by_parent ON entries(scan,parent,bytes);
 CREATE INDEX IF NOT EXISTS by_path ON entries(scan,path);
 CREATE INDEX IF NOT EXISTS by_ext ON entries(scan,ext);
 CREATE INDEX IF NOT EXISTS by_category ON entries(scan,category,dir,bytes);
 DROP INDEX IF EXISTS by_modified;
 CREATE INDEX IF NOT EXISTS search_names ON entries(scan,bytes,id,name);
 PRAGMA user_version=1;
 COMMIT;")
}
pub fn history(db: &Connection) -> Result<Vec<Value>> {
    let mut stmt=db.prepare("SELECT id,root,started,status,files,folders,bytes,errors,free,total FROM scans ORDER BY id DESC")?;
    let rows = stmt.query_map([], |r| {
        let mut v = json!({});
        for key in [
            "id", "started", "files", "folders", "bytes", "errors", "free", "total",
        ] {
            v[key] = json!(r.get::<_, i64>(key)?)
        }
        for key in ["root", "status"] {
            v[key] = json!(r.get::<_, String>(key)?)
        }
        Ok(v)
    })?;
    rows.collect()
}
pub fn finish(db: &Connection, id: i64, status: &str, keep: i64) -> Result<()> {
    db.execute("UPDATE scans SET status=?2, files=(SELECT count(*) FROM entries WHERE scan=?1 AND dir=0), folders=(SELECT count(*) FROM entries WHERE scan=?1 AND dir=1), bytes=(SELECT coalesce(sum(bytes),0) FROM entries WHERE scan=?1 AND dir=0), errors=(SELECT count(*) FROM errors WHERE scan=?1) WHERE id=?1",params![id,status])?;
    if status == "Complete" {
        db.execute("DELETE FROM scans WHERE id IN (SELECT id FROM scans WHERE root=(SELECT root FROM scans WHERE id=?1) AND status!='Running' ORDER BY id DESC LIMIT -1 OFFSET ?2)",params![id,keep.clamp(1,100)])?;
    }
    Ok(())
}
#[test]
fn schema_and_retention() -> Result<()> {
    let c = Connection::open_in_memory()?;
    init(&c)?;
    init(&c)?;
    for id in 1..=3 {
        c.execute(
            "insert into scans(id,root,started,status,free,total) values(?1,'X',0,'Running',0,0)",
            [id],
        )?;
        c.execute(
            "insert into entries(scan,id,dir,bytes) values(?1,1,0,10)",
            [id],
        )?;
        finish(&c, id, "Complete", 2)?;
    }
    let scans = history(&c)?;
    assert_eq!(scans.len(), 2);
    assert_eq!(scans[0]["bytes"], 10);
    assert_eq!(
        c.query_row("select count(*) from entries", [], |r| r.get::<_, i64>(0))?,
        2
    );
    Ok(())
}
pub use rusqlite::types::ValueRef;
