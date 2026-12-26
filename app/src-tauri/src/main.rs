#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use serde_json::Value;
use std::sync::Arc;
use suite_service::App;
use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_opener::OpenerExt;

struct St(Arc<App>);

/// Einziger Eingang aus der Oberfläche. Läuft nie auf dem Fensterfaden.
#[tauri::command]
async fn api(st: tauri::State<'_, St>, cmd: String, args: Value) -> Result<Value, String> {
    let a = st.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.call(&cmd, &args))) {
            Ok(r) => r.map_err(|e| format!("{e:#}")),
            Err(_) => Err(format!("Unerwarteter Fehler bei „{cmd}“. Bitte prüfe den Speicherstand.")),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn open_external(app: tauri::AppHandle, target: String) -> Result<(), String> {
    if !target.starts_with("https://") && !target.starts_with("http://") && !target.starts_with("mailto:") {
        return Err("Nur Webadressen werden geöffnet.".into());
    }
    app.opener().open_url(target, None::<&str>).map_err(|e| e.to_string())
}
#[tauri::command]
fn show_in_folder(app: tauri::AppHandle, path: String) -> Result<(), String> {
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

/// Ablenkungsfrei heißt auch ohne Fensterrahmen und Taskleiste.
#[tauri::command]
fn fullscreen(w: tauri::WebviewWindow, on: bool) -> Result<(), String> {
    if w.is_fullscreen().map_err(|e| e.to_string())? != on {
        w.set_fullscreen(on).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Titelleiste in der Farbe des Themas. Ältere Windows-Versionen lassen das still weg.
#[tauri::command]
fn window_color(w: tauri::WebviewWindow, dark: bool, color: String) {
    #[cfg(windows)]
    {
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(h: *mut std::ffi::c_void, a: u32, v: *const std::ffi::c_void, n: u32) -> i32;
        }
        let Ok(h) = w.hwnd() else { return };
        let set = |a: u32, v: u32| unsafe {
            DwmSetWindowAttribute(h.0 as _, a, &v as *const u32 as _, 4);
        };
        set(20, dark as u32);
        if let Ok(c) = u32::from_str_radix(color.trim_start_matches('#'), 16) {
            // Windows will die Farbe als 0x00BBGGRR
            let c = (c & 0xff) << 16 | (c & 0xff00) | (c >> 16 & 0xff);
            set(35, c);
            set(34, c);
        }
    }
    #[cfg(not(windows))]
    let _ = (w, dark, color);
}

/// Geprüftes Update (oder die Vorversion) starten. Alles ist vorher gesichert, der Installer öffnet das Programm wieder.
#[tauri::command]
fn install_update(app: tauri::AppHandle, st: tauri::State<'_, St>, back: bool) -> Result<(), String> {
    let src = if back { old_version().ok_or("Es liegt keine Vorversion bereit.")? } else { st.0.update_ready().map_err(|e| format!("{e:#}"))? };
    // Aus dem Temp-Ordner starten: der Installer darf dann alles im Programmordner ersetzen
    let run = std::env::temp_dir().join("Autoren-Suite-Update.exe");
    std::fs::copy(&src, &run).map_err(|e| e.to_string())?;
    st.0.shutdown_checked(false).map_err(|e| e.to_string())?;
    std::process::Command::new(&run).args(["/S", "/R"]).spawn().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}
fn old_version() -> Option<std::path::PathBuf> {
    let p = std::env::current_exe().ok()?.parent()?.join("Installer").join("vorher.exe");
    p.exists().then_some(p)
}
#[tauri::command]
fn has_old_version() -> bool {
    old_version().is_some()
}

#[tauri::command]
async fn finish_close(win: tauri::WebviewWindow, skip_backup: bool, state: tauri::State<'_, St>) -> Result<(), String> {
    let a = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        a.shutdown_checked(skip_backup).map_err(|e| e.to_string())?;
        win.hide().ok();
        // Fertig geladenes Update beim Schließen einspielen, ohne es wieder zu öffnen
        if let Some(p) = a.update_on_close() {
            let run = std::env::temp_dir().join("Autoren-Suite-Update.exe");
            if std::fs::copy(&p, &run).is_ok() {
                std::process::Command::new(&run).arg("/S").spawn().ok();
            }
        }
        win.app_handle().exit(0);
        Ok::<(), String>(())
    }).await.map_err(|e| e.to_string())?
}

fn main() {
    // Lese-Schnittstelle: Autoren-Suite.exe --lesen <Projektordner> <Ziel.json>, ohne Fenster
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--lesen") {
        let r = match (args.get(1), args.get(2)) {
            (Some(p), Some(z)) => suite_service::extra::read_project(p.as_ref()).and_then(|v| Ok(std::fs::write(z, serde_json::to_vec_pretty(&v)?)?)),
            _ => Err(std::io::Error::other("Aufruf: --lesen <Projektordner> <Ziel.json>").into()),
        };
        if let Err(e) = r {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        return;
    }
    // Ausgabe ohne Fenster: Autoren-Suite.exe --ausgeben <Projektordner> <epub|kindle|tolino|apple|kobo|pdf|lesen|docx|md> <Zieldatei>
    if args.first().is_some_and(|a| a == "--ausgeben") {
        let r = match (args.get(1), args.get(2).and_then(|k| k.to_str()), args.get(3)) {
            (Some(p), Some(k), Some(z)) => App::new(&std::env::temp_dir().join("Autoren-Suite-Ausgabe")).publish(p.as_ref(), k, z.as_ref()).and_then(|report| {
                if report["errors"].as_u64().unwrap_or(0) > 0 {
                    Err(std::io::Error::other(format!("Ausgabe mit Fehlern: {report}")).into())
                } else {
                    Ok(())
                }
            }),
            _ => Err(std::io::Error::other("Aufruf: --ausgeben <Projektordner> <epub|kindle|tolino|apple|kobo|pdf|lesen|docx|md> <Zieldatei>").into()),
        };
        if let Err(e) = r {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        return;
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                w.unminimize().ok();
                w.set_focus().ok();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![api, finish_close, open_external, show_in_folder, install_update, has_old_version, fullscreen, window_color])
        .setup(|app| {
            // AUTOREN_SUITE_DATEN: anderer Ort für Einstellungen (Tests, Stick)
            let cfg = std::env::var_os("AUTOREN_SUITE_DATEN").map(std::path::PathBuf::from).unwrap_or(app.path().app_data_dir()?);
            app.manage(St(Arc::new(App::new(&cfg))));
            if let Some(w) = app.get_webview_window("main") {
                w.maximize().ok();
                w.show().ok();
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                // Letzte Eingaben abholen, sichern, dann erst schließen
                api.prevent_close();
                if let Some(v) = w.app_handle().get_webview_window("main") {
                    v.eval("window.dispatchEvent(new Event('suite-close'))").ok();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Das Fenster konnte nicht geöffnet werden");
    app.run(|h, e| {
        if let RunEvent::Exit = e {
            h.state::<St>().0.shutdown();
        }
    });
}
