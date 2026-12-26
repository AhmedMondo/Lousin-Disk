//! Resolve snapshot IDs and recheck the entire selected tree before Windows sees it.
use crate::{
    classify::{key, kind, under},
    scan::SKIP,
};
use rusqlite::{params, Connection};
use std::{
    collections::HashSet,
    env, fs,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::*;
type Result<T> = std::result::Result<T, String>;
fn windows_root() -> PathBuf {
    PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
}
pub fn temp_roots() -> [PathBuf; 2] {
    [
        env::var_os("TEMP")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir),
        windows_root().join("Temp"),
    ]
}

pub(crate) fn file_id(path: &Path) -> std::io::Result<(String, u32)> {
    let file = fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_NO_RECALL,
        )
        .open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file handle and output buffer are live throughout the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    if index == 0 || info.dwFileAttributes & SKIP != 0 {
        return Err(std::io::Error::other("Unverifiable file identity"));
    }
    Ok((
        format!("{:x}:{index:x}", info.dwVolumeSerialNumber),
        info.nNumberOfLinks,
    ))
}
fn policy(path: &Path, app: &Path) -> Result<()> {
    let raw = path.to_str().ok_or("Invalid name")?;
    let s = key(raw);
    let b = raw.as_bytes();
    if b.len() < 4
        || !b[0].is_ascii_alphabetic()
        || &b[1..3] != b":\\"
        || raw[3..].contains([':', '/', '\0'])
        || raw[3..]
            .split('\\')
            .any(|x| x.is_empty() || x.ends_with([' ', '.']))
    {
        return Err("Only local child paths are supported".into());
    }
    let root = [b[0] as u16, 58, 92, 0];
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
        return Err("Recycle requires a local fixed drive".into());
    }
    let app = key(&app.to_string_lossy());
    let sys = key(&windows_root().to_string_lossy());
    let win_temp = format!(r"{sys}\temp");
    let protected =
        || Err("Protected location. Use Windows or the official uninstaller.".to_owned());
    if under(&app, &s)
        || under(&s, &app)
        || under(&win_temp, &s)
        || under(&s, &sys) && !under(&s, &win_temp)
    {
        return protected();
    }
    for root in temp_roots() {
        if under(&key(&root.to_string_lossy()), &s) {
            return protected();
        }
    }
    for var in [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
    ] {
        if let Ok(dir) = env::var(var) {
            let k = key(&dir);
            if under(&k, &s) || var.starts_with("Program") && under(&s, &k) {
                return protected();
            }
        }
    }
    if let Ok(home) = env::var("USERPROFILE") {
        for folder in [
            "desktop",
            "documents",
            "downloads",
            "pictures",
            "music",
            "videos",
            "onedrive",
            "appdata",
        ] {
            let k = format!("{}\\{folder}", key(&home));
            if s == k || (matches!(folder, "documents" | "onedrive") && under(&s, &k)) {
                return protected();
            }
        }
    }
    if s[3..].split('\\').any(|c| {
        matches!(c,"$recycle.bin"|"windows" if !under(&s,&win_temp))
            || matches!(
                c,
                "windowsapps"
                    | "system volume information"
                    | "boot"
                    | "recovery"
                    | "program files"
                    | "program files (x86)"
                    | "programdata"
                    | "steamapps"
                    | "epic games"
                    | "xboxgames"
                    | ".git"
                    | ".ssh"
                    | ".aws"
                    | ".gnupg"
                    | "volumes"
                    | "windows.old"
            )
            || c.starts_with(".env")
    }) {
        return protected();
    }
    if &s[3..] == "users" || s.starts_with("c:\\users\\") && s.matches('\\').count() == 2 {
        return protected();
    }
    Ok(())
}

fn guard_path(path: &Path) -> Result<()> {
    for ancestor in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = ancestor.symlink_metadata().map_err(|e| e.to_string())?;
        if m.file_attributes() & SKIP != 0 {
            return Err("Links and offline files are excluded".into());
        }
    }
    Ok(())
}

struct Entry {
    path: String,
    dir: bool,
    len: u64,
    modified: i64,
    created: i64,
    identity: Option<String>,
    category: String,
    attrs: u32,
}
fn read(db: &Connection, scan: i64, id: i64) -> Result<Entry> {
    db.prepare_cached("SELECT path,dir,bytes,modified,created,identity,category,attrs FROM entries WHERE scan=? AND id=?").map_err(|e|e.to_string())?.query_row(params![scan,id],|r|Ok(Entry{path:r.get(0)?,dir:r.get(1)?,len:r.get(2)?,modified:r.get(3)?,created:r.get(4)?,identity:r.get(5)?,category:r.get(6)?,attrs:r.get(7)?})).map_err(|e|e.to_string())
}
pub fn validate_selection(
    db: &Connection,
    scan: i64,
    ids: &[i64],
    app: &Path,
) -> Result<Vec<PathBuf>> {
    if ids.is_empty() || ids.len() > 250 {
        return Err("Select 1–250 items".into());
    }
    let status: String = db
        .query_row("SELECT status FROM scans WHERE id=?", [scan], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if status != "Complete" {
        return Err("Complete the scan before cleanup".into());
    }
    let mut roots = vec![];
    let mut stack = vec![];
    for &id in ids {
        if id <= 1 {
            return Err("The scan root is protected".into());
        }
        let p = PathBuf::from(read(db, scan, id)?.path);
        policy(&p, app)?;
        guard_path(&p)?;
        roots.push(p);
        stack.push(id)
    }
    let mut seen = HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            return Err("Overlapping selection".into());
        }
        let entry = read(db, scan, id)?;
        let p = Path::new(&entry.path);
        policy(p, app)?;
        let m = p
            .symlink_metadata()
            .map_err(|e| format!("{} • {e}", entry.path))?;
        let attrs = m.file_attributes();
        let epoch = |v: u64| (v / 10_000_000) as i64 - 11_644_473_600;
        if attrs & (SKIP | FILE_ATTRIBUTE_SYSTEM) != 0
            || attrs != entry.attrs
            || m.is_dir() != entry.dir
            || (!entry.dir && m.len() != entry.len)
            || epoch(m.last_write_time()) != entry.modified
            || epoch(m.creation_time()) != entry.created
        {
            return Err(format!("Changed or protected • {}", entry.path));
        }
        let (identity, links) = file_id(p).map_err(|e| e.to_string())?;
        if Some(&identity) != entry.identity.as_ref() || (!entry.dir && links > 1) {
            return Err(format!(
                "Identity changed, linked or unavailable. Rescan • {}",
                entry.path
            ));
        }
        let ext = p
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if matches!(
            entry.category.as_str(),
            "Games" | "Projects" | "Cloud" | "Databases" | "Virtual Machines"
        ) || (!entry.dir
            && (matches!(
                kind(&ext),
                "Documents" | "Databases" | "Source" | "Virtual Machines" | "Backups"
            ) || matches!(
                ext.as_str(),
                "pfx"
                    | "pem"
                    | "key"
                    | "p12"
                    | "kdbx"
                    | "sys"
                    | "reg"
                    | "jks"
                    | "ini"
                    | "toml"
                    | "yaml"
                    | "yml"
                    | "json"
            )))
        {
            return Err(format!("Protected item • {}", entry.path));
        }
        if entry.dir {
            let mut children = std::collections::HashMap::new();
            let mut stmt = db
                .prepare_cached("SELECT id,path FROM entries WHERE scan=? AND parent=?")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![scan, id], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (child, name) = row.map_err(|e| e.to_string())?;
                children.insert(name, child);
            }
            for f in fs::read_dir(p).map_err(|e| e.to_string())? {
                let path = f.map_err(|e| e.to_string())?.path();
                let child = children
                    .remove(path.to_str().ok_or("Invalid name")?)
                    .ok_or("Folder includes changed, excluded or unscanned items")?;
                stack.push(child);
            }
            if !children.is_empty() {
                return Err("Folder contents changed. Rescan first".into());
            }
        }
    }
    Ok(roots)
}
