use serde_json::{json, Value};
use std::{
    os::windows::fs::MetadataExt,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Storage::FileSystem::*, System::Com::*, UI::Shell::*};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn string(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
pub fn capacity(path: &str) -> (u64, u64) {
    let (mut free, mut total) = (0, 0);
    let p = wide(path);
    unsafe {
        GetDiskFreeSpaceExW(p.as_ptr(), &mut free, &mut total, null_mut());
    }
    (free, total)
}
pub fn volumes() -> Vec<Value> {
    let mask = unsafe { GetLogicalDrives() };
    let mut list = vec![];
    for i in 0..26 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i) as char);
        let p = wide(&root);
        let (free, total) = capacity(&root);
        if total == 0 {
            continue;
        }
        let mut label = [0; 261];
        let mut fs = [0; 64];
        unsafe {
            GetVolumeInformationW(
                p.as_ptr(),
                label.as_mut_ptr(),
                261,
                null_mut(),
                null_mut(),
                null_mut(),
                fs.as_mut_ptr(),
                64,
            );
        }
        list.push(
            json!({"root":root,"label":string(&label),"fs":string(&fs),"free":free,"total":total}),
        );
    }
    list
}
pub fn validate(s: &str) -> Result<(), String> {
    let path = Path::new(s);
    if s.contains('\0')
        || s.starts_with(r"\\.")
        || s.starts_with(r"\\?")
        || !path.is_absolute()
        || s.contains('/')
        || s.split('\\').any(|p| p == ".." || p == ".")
    {
        return Err("Choose an absolute Windows path".into());
    }
    for item in path.ancestors().filter(|p| p.has_root()) {
        let m = item.symlink_metadata().map_err(|e| format!("{s}: {e}"))?;
        if m.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) != 0 {
            return Err("Reparse point or offline path".into());
        }
    }
    Ok(())
}
pub fn select(s: &str) -> Result<(), String> {
    validate(s)?;
    let path = wide(s);
    // Shell receives an item ID, never a command line or executable path.
    unsafe {
        let init = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let pidl = ILCreateFromPathW(path.as_ptr());
        let ok = !pidl.is_null() && SHOpenFolderAndSelectItems(pidl, 0, null(), 0) >= 0;
        CoTaskMemFree(pidl.cast());
        if init >= 0 {
            CoUninitialize()
        }
        if !ok {
            return Err("Unable to reveal item in Explorer".into());
        }
    }
    Ok(())
}
#[tauri::command]
pub fn system(page: String) -> Result<(), String> {
    let uri = wide(match page.as_str() {
        "apps" => "ms-settings:appsfeatures",
        "storage" => "ms-settings:storagesense",
        "bin" => "shell:RecycleBinFolder",
        _ => return Err("Unknown destination".into()),
    });
    let rc = unsafe { ShellExecuteW(null_mut(), null(), uri.as_ptr(), null(), null(), 1) };
    if rc as usize <= 32 {
        Err("Windows could not open this page".into())
    } else {
        Ok(())
    }
}
