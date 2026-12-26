//! Read-only duplicate pipeline. Intermediate tables live in SQLite's private
//! temporary schema. The previous results survive failed or cancelled runs.
use rusqlite::{params, params_from_iter, Connection};
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
    sync::atomic::{AtomicU8, Ordering},
    time::{Duration, Instant, UNIX_EPOCH},
};

struct Candidate {
    id: i64,
    path: String,
    bytes: u64,
    modified: i64,
    identity: Option<String>,
}

fn checkpoint(control: &AtomicU8) -> io::Result<()> {
    while control.load(Ordering::Relaxed) == 1 {
        std::thread::sleep(Duration::from_millis(80));
    }
    if control.load(Ordering::Relaxed) == 2 {
        return Err(io::Error::other("Cancelled"));
    }
    Ok(())
}

#[cfg(windows)]
fn open(candidate: &Candidate) -> io::Result<(File, String)> {
    use std::os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    };
    use windows_sys::Win32::Storage::FileSystem::*;
    // Reparse points, offline and recall-on-access files must not be hydrated.
    const UNSAFE: u32 = 0x400 | 0x1000 | 0x40000 | 0x400000;
    let reject = || io::Error::other("Not a stable local file");
    let p = Path::new(&candidate.path);
    if !p.is_absolute()
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(reject());
    }
    match p.components().next() {
        Some(std::path::Component::Prefix(pre))
            if matches!(
                pre.kind(),
                std::path::Prefix::Disk(_)
                    | std::path::Prefix::UNC(..)
                    | std::path::Prefix::VerbatimDisk(_)
                    | std::path::Prefix::VerbatimUNC(..)
            ) => {}
        _ => return Err(reject()),
    }
    let mut ancestors: Vec<_> = p.ancestors().collect();
    while let Some(path) = ancestors.pop() {
        if fs::symlink_metadata(path)?.file_attributes() & UNSAFE != 0 {
            return Err(reject());
        }
    }
    let file = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_SEQUENTIAL_SCAN,
        )
        .open(p)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the live File owns this handle and info is writable for the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & UNSAFE != 0 || info.nNumberOfLinks != 1 {
        return Err(reject());
    }
    let index = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
    Ok((file, format!("{:x}:{:x}", info.dwVolumeSerialNumber, index)))
}

#[cfg(unix)]
fn open(candidate: &Candidate) -> io::Result<(File, String)> {
    use std::os::unix::fs::MetadataExt;
    let p = Path::new(&candidate.path);
    if !p.is_absolute()
        || p.ancestors()
            .any(|a| fs::symlink_metadata(a).map_or(true, |m| m.is_symlink()))
    {
        return Err(io::Error::other("Unsupported path"));
    }
    let f = File::open(p)?;
    let meta = f.metadata()?;
    if meta.nlink() != 1 {
        return Err(io::Error::other("Hard link"));
    }
    Ok((f, format!("{:x}:{:x}", meta.dev(), meta.ino())))
}

impl Candidate {
    fn checked(&self) -> io::Result<(File, String)> {
        let (file, identity) = open(self)?;
        let m = file.metadata()?;
        let modified = m
            .modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        if !m.is_file()
            || m.len() != self.bytes
            || modified != self.modified
            || self.identity.as_ref().is_some_and(|old| old != &identity)
        {
            return Err(io::Error::other("File changed"));
        }
        Ok((file, identity))
    }
    fn hash(
        &self,
        partial: bool,
        control: &AtomicU8,
        buf: &mut [u8],
    ) -> io::Result<(String, String)> {
        let (mut f, identity) = self.checked()?;
        let mut remaining = if partial {
            self.bytes.min(16384)
        } else {
            self.bytes
        };
        let mut h = blake3::Hasher::new();
        while remaining > 0 {
            checkpoint(control)?;
            let size = remaining.min(buf.len() as u64) as usize;
            f.read_exact(&mut buf[..size])?;
            h.update(&buf[..size]);
            remaining -= size as u64;
        }
        Ok((h.finalize().to_hex().to_string(), identity))
    }
    fn equals(&self, b: &Self, control: &AtomicU8) -> io::Result<bool> {
        let (mut left, id) = self.checked()?;
        let (mut right, other) = b.checked()?;
        if self.bytes != b.bytes || id == other {
            return Ok(false);
        }
        let mut l = vec![0; 262144];
        let mut r = vec![0; l.len()];
        let mut remaining = self.bytes;
        while remaining > 0 {
            checkpoint(control)?;
            let size = remaining.min(l.len() as u64) as usize;
            left.read_exact(&mut l[..size])?;
            right.read_exact(&mut r[..size])?;
            if l[..size] != r[..size] {
                return Ok(false);
            }
            remaining -= size as u64;
        }
        Ok(true)
    }
}

fn candidate(row: &rusqlite::Row<'_>) -> rusqlite::Result<Candidate> {
    Ok(Candidate {
        id: row.get(0)?,
        path: row.get(1)?,
        bytes: row.get(2)?,
        modified: row.get(3)?,
        identity: row.get(4)?,
    })
}

pub fn run(
    db: &mut Connection,
    scan: i64,
    req: &Value,
    control: &AtomicU8,
    progress: impl Fn(Value),
) -> Result<(), String> {
    let (cond, p) = crate::query::filters(db, req)?;
    let min = req["min"].as_i64().unwrap_or(1024 * 1024).max(1);
    let max = req["max"].as_i64().unwrap_or(i64::MAX);
    if min > max {
        return Err("Maximum size must not be below minimum size".into());
    }
    let name = if req["sameName"].as_bool().unwrap_or(false) {
        "lower(name)"
    } else {
        "''"
    };
    let verify = req["verify"].as_bool().unwrap_or(false);
    let execute = || -> Result<(), Box<dyn std::error::Error>> {
        checkpoint(control)?;
        db.execute_batch("DROP TABLE IF EXISTS temp.sizes;DROP TABLE IF EXISTS temp.prefix;DROP TABLE IF EXISTS temp.full_hash;
            CREATE TEMP TABLE sizes(id INTEGER PRIMARY KEY,len INTEGER,n TEXT);
            CREATE TEMP TABLE prefix(id INTEGER PRIMARY KEY,len INTEGER,n TEXT,digest TEXT,fid TEXT);
            CREATE TEMP TABLE full_hash(id INTEGER PRIMARY KEY,n TEXT,digest TEXT,fid TEXT);")?;
        let tx = db.unchecked_transaction()?;
        tx.execute(&format!("INSERT INTO sizes SELECT id,bytes,{name} FROM entries e WHERE scan={scan} AND dir=0 AND bytes BETWEEN {min} AND {max} AND {cond}"),params_from_iter(p))?;
        tx.execute_batch("CREATE INDEX ix_sizes ON sizes(len,n);")?;
        let mut skipped = 0_u64;
        let mut buf = vec![0; 256 * 1024];
        for partial in [true, false] {
            let (table, keys, stage, insert) = if partial {
                (
                    "sizes",
                    "len,n",
                    "Sample",
                    "INSERT INTO prefix VALUES(?,?,?,?,?)",
                )
            } else {
                (
                    "prefix",
                    "len,n,digest",
                    "BLAKE3",
                    "INSERT INTO full_hash(id,n,digest,fid) VALUES(?1,?3,?4,?5)",
                )
            };
            checkpoint(control)?;
            let query=format!("FROM {table} t JOIN (SELECT {keys} FROM {table} GROUP BY {keys} HAVING count(*)>1) USING({keys})");
            let total = tx.query_row(&format!("SELECT count(*) {query}"), [], |r| {
                r.get::<_, i64>(0)
            })?;
            let mut stmt=tx.prepare(&format!("SELECT t.id,e.path,e.bytes,e.modified,{},t.n {query} JOIN entries e ON e.scan={scan} AND e.id=t.id",if partial{"e.identity"}else{"t.fid"}))?;
            let mut ins = tx.prepare(insert)?;
            let mut rows = stmt.query([])?;
            let mut last = Instant::now();
            let mut files = 0_i64;
            while let Some(row) = rows.next()? {
                checkpoint(control)?;
                let item = candidate(row)?;
                if files == 0 || last.elapsed() >= Duration::from_millis(150) {
                    progress(
                        json!({"files":files,"total":total,"current":item.path,"stage":stage,"skipped":skipped}),
                    );
                    last = Instant::now();
                }
                match item.hash(partial, control, &mut buf) {
                    Ok((hash, identity)) => {
                        ins.execute(params![
                            item.id,
                            item.bytes,
                            row.get::<_, String>(5)?,
                            hash,
                            identity
                        ])?;
                    }
                    Err(_) => {
                        skipped += 1;
                    }
                }
                files += 1;
            }
            progress(
                json!({"files":files,"total":total,"current":"","stage":stage,"skipped":skipped}),
            );
            if partial {
                tx.execute_batch("CREATE INDEX ix_prefix ON prefix(len,n,digest)")?;
            }
        }
        tx.execute_batch("CREATE INDEX ix_full ON full_hash(digest,n)")?;
        // Only publish groups with two or more distinct physical identities.
        tx.execute("DELETE FROM dupes WHERE scan=?", [scan])?;
        let mut reference: Option<Candidate> = None;
        let mut previous = String::new();
        let mut add_ref = false;
        {
            let mut stmt=tx.prepare("SELECT f.id,e.path,e.bytes,e.modified,f.fid,f.digest,f.n FROM full_hash f JOIN (SELECT digest,n FROM full_hash GROUP BY digest,n HAVING count(distinct fid)>1) USING(digest,n) JOIN entries e ON e.id=f.id AND e.scan=? ORDER BY f.digest,f.n,f.id")?;
            let mut rows = stmt.query([scan])?;
            let mut ins = tx.prepare("INSERT INTO dupes VALUES(?,?,?)")?;
            let mut last = Instant::now();
            let mut checked = 0;
            while let Some(row) = rows.next()? {
                checkpoint(control)?;
                let item = candidate(row)?;
                let mut hash: String = row.get(5)?;
                let n: String = row.get(6)?;
                if !n.is_empty() {
                    hash.push(':');
                    hash.push_str(&blake3::hash(n.as_bytes()).to_hex());
                }
                if previous != hash {
                    reference = Some(item);
                    previous = hash;
                    add_ref = true;
                    continue;
                }
                let Some(original) = &reference else { continue };
                if original.identity == item.identity {
                    continue;
                }
                if verify {
                    checked += 1;
                    if checked == 1 || last.elapsed() >= Duration::from_millis(150) {
                        progress(
                            json!({"files":checked,"total":0,"current":item.path,"stage":"Verify","skipped":skipped}),
                        );
                        last = Instant::now();
                    }
                    if !original.equals(&item, control).unwrap_or(false) {
                        skipped += 1;
                        continue;
                    }
                }
                if add_ref {
                    ins.execute(params![scan, original.id, hash])?;
                    add_ref = false;
                }
                ins.execute(params![scan, item.id, hash])?;
            }
        }
        checkpoint(control)?;
        tx.commit()?;
        progress(
            json!({"files":checked_count(db,scan)?,"total":checked_count(db,scan)?,"current":"","stage":"Matches","skipped":skipped}),
        );
        Ok(())
    };
    let result = execute().map_err(|e| e.to_string());
    let _=db.execute_batch("DROP TABLE IF EXISTS temp.sizes; DROP TABLE IF EXISTS temp.prefix; DROP TABLE IF EXISTS temp.full_hash;");
    result
}

fn checked_count(db: &Connection, scan: i64) -> rusqlite::Result<i64> {
    db.query_row("SELECT count(*) FROM dupes WHERE scan=?", [scan], |r| {
        r.get(0)
    })
}

#[test]
fn verifies_beyond_sample_and_preserves_previous_results_on_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::init(&db).unwrap();
    db.execute("INSERT INTO scans(id) VALUES(1)", []).unwrap();
    let mut data = vec![0u8; 20_000];
    for (i, name) in [
        "one",
        "اثنان",
        "three",
        "four",
        "link",
        "missing",
        "changed",
    ]
    .iter()
    .enumerate()
    {
        let path = dir.path().join(name);
        data[19_999] = u8::from(i == 2);
        if i == 4 {
            fs::hard_link(dir.path().join("four"), &path).unwrap();
        } else {
            fs::write(&path, &data).unwrap();
        }
        let modified = fs::metadata(&path)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        db.execute(
            "INSERT INTO entries(scan,id,dir,path,name,bytes,modified) VALUES(1,?,0,?,?,20000,?)",
            params![i + 1, path.to_string_lossy(), name, modified],
        )
        .unwrap();
        if i == 5 {
            fs::remove_file(&path).unwrap();
        }
        if i == 6 {
            fs::write(path, []).unwrap();
        }
    }
    let req = json!({"min":1,"verify":true});
    run(&mut db, 1, &req, &AtomicU8::new(0), |_| {}).unwrap();
    assert_eq!(checked_count(&db, 1).unwrap(), 2);
    let groups = crate::query::query(&db, &json!({"scan":1,"view":"duplicates"})).unwrap();
    assert_eq!(groups["rows"][0]["bytes"], 20_000);
    assert!(run(&mut db, 1, &req, &AtomicU8::new(2), |_| {}).is_err());
    assert_eq!(checked_count(&db, 1).unwrap(), 2);
    run(
        &mut db,
        1,
        &json!({"min":1,"sameName":true}),
        &AtomicU8::new(0),
        |_| {},
    )
    .unwrap();
    assert_eq!(checked_count(&db, 1).unwrap(), 0);
}
