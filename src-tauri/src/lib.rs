//! The desktop shell: a window for the interface, and the few things only a computer can do.
//! Everything about PDFs happens in the interface's own engine, the same as on the website.

mod fonts;

use percent_encoding::percent_decode_str;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

#[derive(Default)]
struct Shell {
    /// Files the person chose. The interface can reach these and nothing else.
    chosen: Mutex<HashSet<PathBuf>>,
    /// Files handed over by the system that the interface has not opened yet.
    waiting: Mutex<Vec<PathBuf>>,
    unsaved: AtomicBool,
}

impl Shell {
    fn choose(&self, p: &Path) -> String {
        self.chosen.lock().unwrap().insert(p.into());
        p.to_string_lossy().into_owned()
    }

    fn may(&self, p: &str) -> Result<PathBuf, String> {
        let p = PathBuf::from(p);
        if self.chosen.lock().unwrap().contains(&p) {
            Ok(p)
        } else {
            Err("This file was not chosen by you.".into())
        }
    }
}

#[tauri::command]
async fn pick(
    window: WebviewWindow,
    shell: State<'_, Shell>,
    extensions: Vec<String>,
    many: bool,
) -> Result<Vec<String>, String> {
    let ext: Vec<&str> = extensions.iter().map(String::as_str).collect();
    let name = if ext == ["pdf"] { "PDF" } else { "Files" };
    let d = window.dialog().file().set_parent(&window).add_filter(name, &ext);
    let files = if many {
        d.blocking_pick_files().unwrap_or_default()
    } else {
        d.blocking_pick_file().into_iter().collect()
    };
    Ok(files.into_iter().filter_map(|f| f.into_path().ok()).map(|p| shell.choose(&p)).collect())
}

#[tauri::command]
async fn save_where(
    window: WebviewWindow,
    shell: State<'_, Shell>,
    name: String,
) -> Result<Option<String>, String> {
    let ext = name.rsplit_once('.').map_or("pdf", |n| n.1).to_string();
    let f = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter(ext.to_uppercase(), &[&ext])
        .set_file_name(&name)
        .blocking_save_file();
    Ok(f.and_then(|f| f.into_path().ok()).map(|p| {
        // Some systems leave out the ending.
        let p = if p.extension().is_none() { p.with_extension(&ext) } else { p };
        shell.choose(&p)
    }))
}

#[tauri::command]
async fn read_file(shell: State<'_, Shell>, path: String) -> Result<Response, String> {
    let p = shell.may(&path)?;
    std::fs::read(p).map(Response::new).map_err(|e| e.to_string())
}

#[tauri::command]
async fn write_file(shell: State<'_, Shell>, request: Request<'_>) -> Result<(), String> {
    let path = request.headers().get("path").and_then(|p| p.to_str().ok()).ok_or("no path")?;
    let path = shell.may(&percent_decode_str(path).decode_utf8().map_err(|e| e.to_string())?)?;
    let InvokeBody::Raw(data) = request.body() else { return Err("no data".into()) };
    replace(&path, data).map_err(|e| format!("The file could not be saved: {e}"))
}

/// Writes next to the file first, so that a full disk or a crash never costs the old version.
fn replace(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".saving");
    let part = path.with_file_name(name);
    let done = std::fs::write(&part, data).and_then(|()| {
        if let Ok(m) = std::fs::metadata(path) {
            std::fs::set_permissions(&part, m.permissions())?;
        }
        std::fs::rename(&part, path)
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

#[tauri::command]
fn startup_files(shell: State<'_, Shell>) -> Vec<String> {
    let files = std::mem::take(&mut *shell.waiting.lock().unwrap());
    files.iter().map(|p| shell.choose(p)).collect()
}

#[tauri::command]
async fn system_font(name: String) -> Response {
    Response::new(fonts::find(&name).unwrap_or_default())
}

#[tauri::command]
fn unsaved(shell: State<'_, Shell>, yes: bool) {
    shell.unsaved.store(yes, Ordering::Relaxed);
}

#[tauri::command]
fn visit(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only web pages can be opened.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Hands files to the interface, now or when it is ready.
fn hand_over(app: &AppHandle, files: Vec<PathBuf>) {
    if files.is_empty() {
        return;
    }
    app.state::<Shell>().waiting.lock().unwrap().extend(files);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.eval("dispatchEvent(new CustomEvent('dragonfly-files'))");
    }
}

fn files_in(args: impl IntoIterator<Item = String>, dir: &Path) -> Vec<PathBuf> {
    args.into_iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .map(|a| dir.join(a))
        .filter(|p| p.is_file())
        .collect()
}

pub fn run() {
    let app = tauri::Builder::default()
        // A second start hands its files to the window that is already open.
        .plugin(tauri_plugin_single_instance::init(|app, args, dir| {
            hand_over(app, files_in(args, Path::new(&dir)));
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Shell::default())
        .setup(|app| {
            let dir = std::env::current_dir().unwrap_or_default();
            app.state::<Shell>().waiting.lock().unwrap().extend(files_in(std::env::args(), &dir));
            Ok(())
        })
        .on_window_event(|window, event| {
            let WindowEvent::CloseRequested { api, .. } = event else { return };
            if !window.state::<Shell>().unsaved.load(Ordering::Relaxed) {
                return;
            }
            api.prevent_close();
            let w = window.clone();
            window
                .dialog()
                .message("There are changes you have not saved. They are lost when you close now.")
                .title("Close without saving?")
                .kind(MessageDialogKind::Warning)
                .buttons(MessageDialogButtons::OkCancelCustom("Close anyway".into(), "Go back".into()))
                .parent(window)
                .show(move |yes| {
                    if yes {
                        let _ = w.destroy();
                    }
                });
        })
        .invoke_handler(tauri::generate_handler![
            pick,
            save_where,
            read_file,
            write_file,
            startup_files,
            system_font,
            unsaved,
            visit
        ])
        .build(tauri::generate_context!())
        .expect("the window can be made");
    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = _event {
            hand_over(_app, urls.iter().filter_map(|u| u.to_file_path().ok()).collect());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_chosen_files_can_be_reached() {
        let s = Shell::default();
        assert!(s.may("/etc/passwd").is_err());
        let p = s.choose(Path::new("/tmp/a.pdf"));
        assert!(s.may(&p).is_ok());
        assert!(s.may("/tmp/../tmp/a.pdf").is_err());
    }

    #[test]
    fn saving_replaces_the_file_and_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("dragonfly-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.pdf");
        std::fs::write(&f, "old").unwrap();
        replace(&f, b"new").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
