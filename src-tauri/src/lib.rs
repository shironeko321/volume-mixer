pub mod features;
use std::{thread, time::Duration};

use crate::features::sound::{get_audio_sessions_data, set_app_volume_by_pid, AudioAppInfo};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WindowEvent,
};

#[tauri::command]
fn change_volume(pid: u32, volume: f32) -> Result<(), String> {
    set_app_volume_by_pid(pid, volume).map_err(|e| e.to_string())
}

pub fn start_audio_broadcaster(app: AppHandle) {
    thread::spawn(move || {
        loop {
            // 1. Ambil data mixer Anda (list audio aktif, volume, peak, icon)
            let sessions: Vec<AudioAppInfo> = get_audio_sessions_data().unwrap_or_default();

            // 2. Kirim data ke frontend dengan nama event "audio-update"
            let _ = app.emit("audio-update", &sessions);

            // 3. Jeda sejenak (misal 60ms agar mulus tapi tidak boros CPU)
            thread::sleep(Duration::from_millis(60));
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![change_volume])
        .setup(|app| {
            start_audio_broadcaster(app.handle().clone());

            // 1. Buat menu untuk klik kanan / klik tray
            let quit_item = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
            let show_item = MenuItem::with_id(app, "show", "Buka Mixer", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            // 2. Build icon system tray
            let _tray = TrayIconBuilder::new()
                .menu(&tray_menu)
                .icon(app.default_window_icon().unwrap().clone())
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "quit" => {
                        app.exit(0);
                    }
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    // Opsional: Klik kiri pada ikon tray untuk memunculkan kembali jendela
                    if let TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            // 3. Cegah aplikasi tertutup saat tombol 'X' ditekan, sembunyikan saja ke tray
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
