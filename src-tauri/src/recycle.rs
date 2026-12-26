use super::{err, exclusive, AppHandle, Manager, Reply, Store};
use engine::cleanup;
use std::path::PathBuf;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use windows::{
    core::HSTRING,
    Win32::{System::Com::*, UI::Shell::*},
};

#[tauri::command]
pub fn temporary_locations() -> Vec<String> {
    cleanup::temp_roots()
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

fn shell_recycle(paths: &[PathBuf]) -> Reply<()> {
    // Run in a dedicated STA. Windows owns prompts and the Recycle Bin.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(err)?;
        let result = (|| -> Reply<()> {
            let op: IFileOperation =
                CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER).map_err(err)?;
            op.SetOperationFlags(
                FOFX_RECYCLEONDELETE
                    | FOF_ALLOWUNDO
                    | FOF_WANTNUKEWARNING
                    | FOF_NO_CONNECTED_ELEMENTS,
            )
            .map_err(err)?;
            for path in paths {
                let item: IShellItem =
                    SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)
                        .map_err(err)?;
                op.DeleteItem(&item, None).map_err(err)?;
            }
            op.PerformOperations().map_err(err)?;
            if op.GetAnyOperationsAborted().map_err(err)?.as_bool() {
                return Err(
                    "Windows cancelled or skipped items. Rescan to check the result.".into(),
                );
            }
            if paths.iter().any(|p| p.try_exists().unwrap_or(true)) {
                return Err("Some items remain. Rescan and check permissions.".into());
            }
            Ok(())
        })();
        CoUninitialize();
        result
    }
}

#[tauri::command]
pub async fn recycle(app: AppHandle, scan: i64, ids: Vec<i64>, ar: bool) -> Reply<()> {
    exclusive(app,move|app|{
 let state=app.state::<Store>();
 let db=state.open()?;
 let data=state.path.parent().ok_or("No data directory")?;
 let check=||cleanup::validate_selection(&db,scan,&ids,data);
 let paths=check()?;
 let first=paths[0].display();
 let question=if ar{format!("نقل {} من العناصر إلى سلة المحذوفات؟\n{}\nيشمل ذلك محتويات المجلدات المحددة. ألغِ العملية إذا عرض ويندوز الحذف النهائي.",paths.len(),first)}else{format!("Move {} selected item(s) to the Recycle Bin?\n{}\nIncludes all contents of selected folders. Cancel if Windows offers permanent deletion.",paths.len(),first)};
 if !app.dialog().message(question).title("Lousin Disk").kind(MessageDialogKind::Warning).buttons(MessageDialogButtons::OkCancel).blocking_show(){return Err("Cancelled".into())}
 let verified=check()?;
 if paths!=verified{return Err("Selection changed".into())}
 std::thread::spawn(move||shell_recycle(&verified)).join().map_err(|_|"Windows operation failed")?
 }).await
}
