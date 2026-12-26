//! A bounded batch of files goes through Rayon. SQLite doubles as the
//! directory work list so only open ancestors need to stay in memory.
use crate::classify::{self, Classifier, Markers, Owner};
use rayon::prelude::*;
use rusqlite::{params, Connection, OptionalExtension, Result as DbResult};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io,
    mem::{offset_of, size_of},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    sync::atomic::{AtomicU8, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::ERROR_NO_MORE_FILES, Storage::FileSystem::*};

pub(crate) const SKIP: u32 = FILE_ATTRIBUTE_REPARSE_POINT
    | FILE_ATTRIBUTE_OFFLINE
    | FILE_ATTRIBUTE_RECALL_ON_OPEN
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
const FLAGS: u32 =
    FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_BACKUP_SEMANTICS;

fn epoch(t: u64) -> i64 {
    (t / 10_000_000) as i64 - 11_644_473_600
}

#[derive(Default)]
struct Item {
    path: PathBuf,
    len: i64,
    allocated: Option<i64>,
    modified: i64,
    created: i64,
    attrs: u32,
    identity: Option<String>,
    links: bool,
}
impl Item {
    fn basic(path: PathBuf, m: &fs::Metadata) -> Self {
        Self {
            path,
            len: m.len() as i64,
            modified: epoch(m.last_write_time()),
            created: epoch(m.creation_time()),
            attrs: m.file_attributes(),
            ..Default::default()
        }
    }
    fn dir(&self) -> bool {
        self.attrs & FILE_ATTRIBUTE_DIRECTORY != 0
    }
    fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| self.path.to_str().unwrap_or_default())
    }
    fn inspect(&mut self) -> io::Result<()> {
        let f = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FLAGS)
            .open(&self.path)?;
        let info = information(&f)?;
        if info.dwFileAttributes & SKIP != 0
            || info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0
        {
            return Err(io::Error::other("Attributes changed during scan"));
        }
        let mut st = FILE_STANDARD_INFO::default();
        // SAFETY: the handle is live and st is the requested Windows structure.
        if unsafe {
            GetFileInformationByHandleEx(
                f.as_raw_handle(),
                FileStandardInfo,
                (&mut st as *mut FILE_STANDARD_INFO).cast(),
                size_of::<FILE_STANDARD_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        self.allocated =
            if self.attrs & (FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_SPARSE_FILE) != 0 {
                let mut compression = FILE_COMPRESSION_INFO::default();
                // SAFETY: fixed-size out buffer and a live file handle.
                if unsafe {
                    GetFileInformationByHandleEx(
                        f.as_raw_handle(),
                        FileCompressionInfo,
                        (&mut compression as *mut FILE_COMPRESSION_INFO).cast(),
                        size_of::<FILE_COMPRESSION_INFO>() as u32,
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error());
                }
                Some(compression.CompressedFileSize)
            } else {
                Some(st.AllocationSize)
            };
        self.len = st.EndOfFile;
        let idx = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
        if idx != 0 {
            self.identity = Some(format!("{:x}:{idx:x}", info.dwVolumeSerialNumber));
        }
        self.links = st.NumberOfLinks > 1;
        Ok(())
    }
}
fn information(f: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: f is borrowed for the call, info is a correctly sized out parameter.
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info)
}

// Directory enumeration via a non-elevated metadata handle. The provider can
// reject this information class, in which case read_dir is used from the start.
struct Fast {
    handle: File,
    volume: u32,
    path: PathBuf,
    buf: Vec<u64>,
    cursor: Option<usize>,
}
impl Fast {
    fn open(path: &Path) -> io::Result<Self> {
        let handle = OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES)
            .custom_flags(FLAGS)
            .open(path)?;
        let info = information(&handle)?;
        if info.dwFileAttributes & SKIP != 0 {
            return Err(io::Error::other("Unsafe folder"));
        }
        let mut this = Self {
            handle,
            volume: info.dwVolumeSerialNumber,
            path: path.to_owned(),
            buf: vec![0; 8192],
            cursor: None,
        };
        this.fill()?;
        Ok(this)
    }
    fn fill(&mut self) -> io::Result<()> {
        // SAFETY: a live directory handle and an 8-byte aligned 64 KiB output buffer.
        if unsafe {
            GetFileInformationByHandleEx(
                self.handle.as_raw_handle(),
                FileIdBothDirectoryInfo,
                self.buf.as_mut_ptr().cast(),
                (self.buf.len() * 8) as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        self.cursor = Some(0);
        Ok(())
    }
    fn next_item(&mut self) -> io::Result<Item> {
        type Info = FILE_ID_BOTH_DIR_INFO;
        loop {
            if self.cursor.is_none() {
                self.fill()?
            }
            let pos = self.cursor.take().unwrap();
            let cap = self.buf.len() * 8;
            let bad = || io::Error::other("Malformed directory metadata");
            if pos + size_of::<Info>() > cap {
                return Err(bad());
            }
            let start = pos + offset_of!(Info, FileName);
            // SAFETY: fixed header is in the initialized buffer. Copy unaligned
            // to avoid assuming anything about provider offsets.
            let x = unsafe {
                self.buf
                    .as_ptr()
                    .cast::<u8>()
                    .add(pos)
                    .cast::<Info>()
                    .read_unaligned()
            };
            let end = start + x.FileNameLength as usize;
            if end > cap || (end | start) & 1 != 0 {
                return Err(bad());
            }
            if x.NextEntryOffset > 0 {
                let next = pos + x.NextEntryOffset as usize;
                if next < end || next > cap {
                    return Err(bad());
                }
                self.cursor = Some(next);
            }
            // SAFETY: both bounds checked above, aligned to WCHAR.
            let w = unsafe {
                std::slice::from_raw_parts(
                    self.buf.as_ptr().cast::<u8>().add(start).cast::<u16>(),
                    (end - start) / 2,
                )
            };
            let name = String::from_utf16(w).map_err(|_| bad())?;
            if name == "." || name == ".." {
                continue;
            }
            if name.is_empty() || name.contains(['\\', '/', ':', '\0']) {
                return Err(bad());
            }
            let id = x.FileId as u64;
            return Ok(Item {
                path: self.path.join(name),
                len: x.EndOfFile,
                allocated: Some(x.AllocationSize),
                modified: epoch(x.LastWriteTime as u64),
                created: epoch(x.CreationTime as u64),
                attrs: x.FileAttributes,
                identity: (id != 0).then(|| format!("{:x}:{id:x}", self.volume)),
                links: true,
            });
        }
    }
}
impl Iterator for Fast {
    type Item = io::Result<Item>;
    fn next(&mut self) -> Option<Self::Item> {
        match self.next_item() {
            Err(e) if e.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) => None,
            r => Some(r),
        }
    }
}
fn listing(path: &Path, quick: bool) -> io::Result<Box<dyn Iterator<Item = io::Result<Item>>>> {
    if quick {
        if let Ok(fast) = Fast::open(path) {
            return Ok(Box::new(fast));
        }
    }
    Ok(Box::new(fs::read_dir(path)?.map(|f| {
        let f = f?;
        Ok(Item::basic(f.path(), &f.metadata()?))
    })))
}

struct Frame {
    id: i64,
    path: PathBuf,
    owner: Option<Owner>,
    cursor: i64,
    end: i64,
    bytes: i64,
    allocated: Option<i64>,
}

struct Walk<'a> {
    db: &'a Connection,
    scan: i64,
    control: &'a AtomicU8,
    progress: &'a dyn Fn(Value),
    last: Instant,
    files: i64,
    folders: i64,
    bytes: i64,
    errors: i64,
    next: i64,
    classifier: Classifier,
    exclude: Vec<String>,
    mask: u32,
    quick: bool,
    deep: bool,
    low: bool,
    pool: rayon::ThreadPool,
    filters: Option<CustomFilters>,
}

#[derive(Default)]
struct CustomFilters {
    extensions: Vec<String>,
    min: i64,
    max: Option<i64>,
}
impl CustomFilters {
    fn includes(&self, item: &Item) -> bool {
        item.dir()
            || (item.len >= self.min
                && self.max.is_none_or(|max| item.len <= max)
                && (self.extensions.is_empty()
                    || item
                        .path
                        .extension()
                        .and_then(|x| x.to_str())
                        .is_some_and(|x| {
                            self.extensions
                                .iter()
                                .any(|wanted| x.eq_ignore_ascii_case(wanted))
                        })))
    }
}
impl Walk<'_> {
    fn tick(&mut self, path: &Path, force: bool) -> DbResult<bool> {
        if force
            || self.last.elapsed() >= Duration::from_millis(250)
            || self.control.load(Ordering::Relaxed) != 0
        {
            self.db.execute_batch("COMMIT")?;
            (self.progress)(
                json!({"files":self.files,"folders":self.folders,"bytes":self.bytes,"path":path,"errors":self.errors}),
            );
            while self.control.load(Ordering::Relaxed) == 1 {
                thread::sleep(Duration::from_millis(80))
            }
            self.db.execute_batch("BEGIN")?;
            self.last = Instant::now();
        }
        Ok(self.control.load(Ordering::Relaxed) != 2)
    }
    fn error(&mut self, path: &Path, e: impl std::fmt::Display) -> DbResult<()> {
        self.errors += 1;
        self.db
            .prepare_cached("INSERT INTO errors(scan,path,message) VALUES(?,?,?)")?
            .execute(params![self.scan, path.to_string_lossy(), e.to_string()])?;
        Ok(())
    }
    fn insert(&mut self, f: &Item, parent: i64, owner: Option<&Owner>) -> DbResult<()> {
        let path = f.path.to_str().unwrap();
        let key = classify::key(path);
        let name = f.name();
        let ext = if f.dir() {
            String::new()
        } else {
            f.path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase()
        };
        let kind = if f.dir() {
            "Folder"
        } else {
            classify::kind(&ext)
        };
        let part = classify::part(&key, &ext);
        let custom = self.classifier.override_for(&key, name);
        let owner = custom
            .as_ref()
            .filter(|c| owner.is_none_or(|o| o.reason != c.reason))
            .or(owner);
        let (category, who, confidence, reason) = if let Some(o) = owner {
            (
                o.category.as_str(),
                o.name.as_str(),
                o.confidence,
                o.reason.as_str(),
            )
        } else if f.dir() {
            ("Other", "", 0, "Folder")
        } else if kind == "Other" {
            ("Other", "", 0, "Unrecognized format")
        } else {
            (kind, "", 70, "File extension")
        };
        self.next += 1;
        self.db.prepare_cached("INSERT INTO entries(scan,id,parent,path,name,dir,bytes,allocated,modified,created,attrs,ext,category,owner,kind,reason,confidence,part,identity) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")?.execute(params![self.scan,self.next,parent,path,name,f.dir(),if f.dir(){0}else{f.len},f.allocated,f.modified,f.created,f.attrs,ext,category,who,kind,reason,confidence,part,f.identity])?;
        if f.dir() {
            self.folders += 1
        } else {
            self.files += 1;
            self.bytes += f.len
        }
        Ok(())
    }
    fn process(&mut self, frame: &mut Frame) -> DbResult<()> {
        let path = &frame.path;
        let key = classify::key(&path.to_string_lossy());
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or(&key);
        match fs::symlink_metadata(path) {
            Ok(m) if m.file_attributes() & SKIP == 0 && m.is_dir() => (),
            Ok(_) => {
                frame.allocated = None;
                return self.error(path, "Folder changed or became a reparse point");
            }
            Err(e) => {
                frame.allocated = None;
                return self.error(path, e);
            }
        }
        let mut iter = match listing(path, !self.deep) {
            Ok(i) => i,
            Err(e) => {
                frame.allocated = None;
                return self.error(path, e);
            }
        };
        let mut batch = Vec::with_capacity(32);
        let mut markers = Markers::default();
        let mut first = true;
        loop {
            if !self.tick(path, false)? {
                break;
            }
            let mut count = 0;
            for item in iter.by_ref().take(512) {
                count += 1;
                let f = match item {
                    Ok(f) => f,
                    Err(e) => {
                        self.error(path, e)?;
                        frame.allocated = None;
                        return Ok(());
                    }
                };
                if f.attrs & self.mask != 0 {
                    continue;
                }
                let Some(p) = f.path.to_str() else {
                    self.error(path, "Invalid UTF-16 name")?;
                    continue;
                };
                if !self.exclude.is_empty() {
                    let normalized = classify::key(p);
                    if self.exclude.iter().any(|x| classify::under(&normalized, x)) {
                        continue;
                    }
                }
                if f.attrs & SKIP != 0 {
                    self.error(&f.path, "Skipped reparse point or offline placeholder")?;
                    continue;
                }
                let lower = f.name().to_lowercase();
                markers.observe(&lower);
                if !self.quick
                    && key.ends_with("\\steamapps")
                    && lower.starts_with("appmanifest_")
                    && lower.ends_with(".acf")
                {
                    self.classifier.remember_steam(&f.path, &key)
                }
                if self
                    .filters
                    .as_ref()
                    .is_none_or(|filter| filter.includes(&f))
                {
                    batch.push(f);
                }
            }
            let found =
                self.classifier
                    .folder(path, &key, name, frame.owner.as_ref(), &markers, self.deep);
            if first || found.as_ref().map(|x| &x.reason) != frame.owner.as_ref().map(|x| &x.reason)
            {
                if let Some(o) = &found {
                    self.db.prepare_cached("UPDATE entries SET category=?,owner=?,confidence=?,reason=? WHERE scan=? AND id=?")?.execute(params![o.category,o.name,o.confidence,o.reason,self.scan,frame.id])?;
                    if !first {
                        self.db.execute("UPDATE entries SET category=?,owner=?,confidence=?,reason=? WHERE scan=? AND parent=? AND confidence<100",params![o.category,o.name,o.confidence,o.reason,self.scan,frame.id])?;
                    }
                }
                frame.owner = found;
                first = false;
            }
            let control = self.control;
            let needs_metadata = batch.iter().any(|f| {
                (f.dir() && f.identity.is_none())
                    || (!f.dir()
                        && (f.allocated.is_none()
                            || f.attrs & (FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_SPARSE_FILE)
                                != 0))
            });
            let failures = if !needs_metadata {
                Vec::new()
            } else {
                self.pool.install(|| {
                    batch
                        .par_iter_mut()
                        .filter_map(|f| {
                            if f.dir() {
                                f.allocated = None;
                                if f.identity.is_none() {
                                    f.identity = crate::cleanup::file_id(&f.path).ok().map(|v| v.0);
                                }
                                return None;
                            }
                            if f.allocated.is_some()
                                && f.attrs
                                    & (FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_SPARSE_FILE)
                                    == 0
                                || control.load(Ordering::Relaxed) == 2
                            {
                                return None;
                            }
                            f.allocated = None;
                            f.inspect().err().map(|e| (f.path.clone(), e))
                        })
                        .collect::<Vec<_>>()
                })
            };
            for (p, e) in failures {
                self.error(&p, e)?
            }
            for mut f in batch.drain(..) {
                if !f.dir() {
                    if f.links && f.allocated != Some(0) {
                        if let Some(id) = &f.identity {
                            if self
                                .db
                                .prepare_cached("INSERT OR IGNORE INTO scan_links VALUES (?)")?
                                .execute([id])?
                                == 0
                            {
                                f.allocated = Some(0)
                            }
                        }
                    }
                    frame.bytes += f.len;
                    frame.allocated = frame.allocated.zip(f.allocated).map(|(a, b)| a + b);
                }
                self.insert(&f, frame.id, frame.owner.as_ref())?;
            }
            if self.low {
                thread::sleep(Duration::from_millis(3))
            }
            if count < 512 {
                break;
            }
        }
        frame.end = self.next;
        Ok(())
    }
    fn visit(&mut self, root: &Path, meta: &fs::Metadata) -> DbResult<()> {
        self.insert(&Item::basic(root.to_owned(), meta), 0, None)?;
        let mut stack = vec![Frame {
            id: 1,
            path: root.to_owned(),
            cursor: 2,
            end: 0,
            owner: None,
            bytes: 0,
            allocated: Some(0),
        }];
        while let Some(mut frame) = stack.pop() {
            if frame.end == 0 {
                self.process(&mut frame)?
            }
            if self.control.load(Ordering::Relaxed) != 2 && frame.cursor <= frame.end {
                let next=self.db.prepare_cached("SELECT id,path FROM entries NOT INDEXED WHERE scan=? AND id BETWEEN ? AND ? AND dir=1 ORDER BY id LIMIT 1")?.query_row(params![self.scan,frame.cursor,frame.end],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).optional()?;
                if let Some((id, path)) = next {
                    frame.cursor = id + 1;
                    let child = Frame {
                        id,
                        path: path.into(),
                        cursor: self.next + 1,
                        end: 0,
                        owner: frame.owner.clone(),
                        bytes: 0,
                        allocated: Some(0),
                    };
                    stack.push(frame);
                    stack.push(child);
                    continue;
                }
            }
            self.db
                .prepare_cached("UPDATE entries SET bytes=?, allocated=? WHERE scan=? AND id=?")?
                .execute(params![frame.bytes, frame.allocated, self.scan, frame.id])?;
            if let Some(parent) = stack.last_mut() {
                parent.bytes += frame.bytes;
                parent.allocated = parent.allocated.zip(frame.allocated).map(|(a, b)| a + b);
            }
        }
        self.tick(root, true)?;
        Ok(())
    }
}

pub fn run(
    db: &mut Connection,
    scan: i64,
    root: &Path,
    settings: &Value,
    control: &AtomicU8,
    progress: impl Fn(Value),
) -> Result<(), String> {
    let unsafe_component = |p: Component<'_>| match p {
        Component::ParentDir => true,
        Component::Prefix(prefix) => !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::UNC(..)),
        Component::Normal(s) => s.to_string_lossy().contains([':', '\0']),
        _ => false,
    };
    if !root.is_absolute() || root.to_str().is_none() || root.components().any(unsafe_component) {
        return Err("Choose an absolute Windows drive or share path".into());
    }
    let exclude: Vec<_> = settings["exclusions"]
        .as_str()
        .unwrap_or("")
        .lines()
        .map(|p| classify::key(p.trim()))
        .filter(|p| !p.is_empty())
        .collect();
    let key = classify::key(root.to_str().unwrap());
    if exclude.iter().any(|p| classify::under(&key, p)) {
        return Err("Selected path is excluded".into());
    }
    let mut meta = None;
    for p in root.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if !m.is_dir() || m.file_attributes() & SKIP != 0 {
            return Err(format!(
                "Cannot traverse link, placeholder or file: {}",
                p.display()
            ));
        }
        meta = Some(m)
    }
    let mut mask = 0;
    if settings["hidden"] == false {
        mask |= FILE_ATTRIBUTE_HIDDEN
    }
    if settings["system"] == false {
        mask |= FILE_ATTRIBUTE_SYSTEM
    }
    let low = settings["low"] == true;
    let threads = if low {
        1
    } else {
        settings["threads"].as_u64().unwrap_or(4).clamp(1, 32) as usize
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .start_handler(move |_| {
            if low {
                use windows_sys::Win32::System::Threading::{
                    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
                };
                // SAFETY: this worker owns its current pseudo-handle. The thread
                // exits with the scan's private pool.
                unsafe {
                    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
                }
            }
        })
        .build()
        .map_err(|e| e.to_string())?;
    let mut w = Walk {
        db,
        scan,
        control,
        progress: &progress,
        last: Instant::now(),
        files: 0,
        folders: 0,
        bytes: 0,
        errors: 0,
        next: 0,
        classifier: Classifier::new(settings["rules"].as_str().unwrap_or("")),
        exclude,
        mask,
        quick: settings["mode"] == "Quick",
        deep: settings["mode"] == "Deep",
        low,
        pool,
        filters: (settings["mode"] == "Custom").then(|| CustomFilters {
            extensions: settings["includeExt"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(|s| s.trim().trim_start_matches('.').to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            min: settings["minBytes"].as_i64().unwrap_or(0),
            max: settings["maxBytes"].as_i64().filter(|n| *n > 0),
        }),
    };
    // A TEMP B-tree can spill instead of retaining millions of file IDs on the heap.
    db.execute_batch("DROP TABLE IF EXISTS temp.scan_links; CREATE TEMP TABLE scan_links(id TEXT PRIMARY KEY) WITHOUT ROWID; BEGIN").map_err(|e|e.to_string())?;
    match w
        .visit(root, &meta.unwrap())
        .and_then(|_| db.execute_batch("COMMIT; DROP TABLE temp.scan_links;"))
    {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = db.execute_batch("ROLLBACK");
            Err(e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database;
    fn fixture() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        database::init(&c).unwrap();
        c.execute("insert into scans(id) values(1)", []).unwrap();
        c
    }

    #[test]
    fn windows_modes_unicode_hardlinks_exclusions_and_project_totals() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path();
        let nested = path.join("تجربة").join("node_modules").join("thing");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir(path.join("empty")).unwrap();
        fs::write(path.join("تجربة/package.json"), b"{}").unwrap();
        fs::write(nested.join("package.json"), b"{}").unwrap();
        let movie = nested.join("movie.mkv");
        fs::write(&movie, vec![1; 8192]).unwrap();
        fs::hard_link(&movie, nested.join("link.mkv")).unwrap();
        let excluded = path.join("excluded");
        fs::write(&excluded, b"skip").unwrap();
        for mode in ["Standard", "Quick", "Deep", "Custom"] {
            let mut db = fixture();
            let settings = json!({"mode":mode,"exclusions":excluded});
            run(&mut db, 1, path, &settings, &AtomicU8::new(0), |_| {}).unwrap();
            let scalar = |sql: &str| db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
            assert_eq!(scalar("select count(*) from errors"), 0);
            assert_eq!(scalar("select bytes from entries where id=1"), 16388);
            assert_eq!(scalar("select bytes from entries where name='empty'"), 0);
            assert_eq!(scalar("select count(*) from entries where part='Dependencies' and kind='Videos' and category='Projects' and owner='تجربة'"),2);
            assert_eq!(
                scalar("select count(distinct identity) from entries where ext='mkv'"),
                1
            );
            assert_eq!(
                scalar("select count(*) from entries where ext='mkv' and allocated=0"),
                1
            );
        }
    }

    #[test]
    fn large_directory_and_custom_filter_keep_manifest_ownership() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let steam = root.join("steamapps");
        let game = steam.join("common").join("Foo");
        fs::create_dir_all(&game).unwrap();
        fs::write(
            steam.join("appmanifest_1.acf"),
            "\"name\" \"Foo Deluxe\"\n\"installdir\" \"Foo\"",
        )
        .unwrap();
        for n in 0..520 {
            fs::write(game.join(format!("{n}.DLL")), b"1234").unwrap();
        }
        fs::write(game.join("small.dll"), b"0").unwrap();
        fs::write(game.join("other.txt"), b"1234").unwrap();
        let mut db = fixture();
        run(
            &mut db,
            1,
            root,
            &json!({"mode":"Custom","includeExt":".dll, mkv","minBytes":2}),
            &AtomicU8::new(0),
            |_| {},
        )
        .unwrap();
        assert_eq!(db.query_row("select count(*) from entries where dir=0 and owner='Foo Deluxe' and category='Games' and kind='Programs'",[],|r|r.get::<_,i64>(0)).unwrap(),520);
        assert_eq!(
            db.query_row("select bytes from entries where id=1", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2080
        );
    }

    #[test]
    fn cancellation_and_unsafe_roots() {
        let mut db = fixture();
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("hello"), b"abc").unwrap();
        let cancel = AtomicU8::new(2);
        assert!(run(
            &mut db,
            1,
            Path::new(r"\\.\PhysicalDrive0"),
            &json!({}),
            &cancel,
            |_| {}
        )
        .is_err());
        assert!(run(
            &mut db,
            1,
            &temp.path().join(".."),
            &json!({}),
            &cancel,
            |_| {}
        )
        .is_err());
        run(&mut db, 1, temp.path(), &json!({}), &cancel, |_| {}).unwrap();
        assert_eq!(
            db.query_row("select count(*) from entries where dir=0", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
