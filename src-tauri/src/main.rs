// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod commands;
mod dto;
mod platform;
mod qr;
mod selftest;
mod state;

use std::time::Duration;

use pwman_core::config::{self, AppConfig};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

use crate::state::AppState;

/// Show and focus the main window (it is created hidden).
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main")
        && !window.is_visible().unwrap_or(true)
    {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn main() {
    let self_test = selftest::from_args();
    let config = AppConfig::load();
    commands::apply_language(&config);

    let mut builder = tauri::Builder::default();
    if self_test.is_none() {
        // Must be the first plugin: a second launch just focuses the running window.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
        // In portable mode nothing is written to the user's profile, so the window size isn't remembered.
        if config::portable_root().is_none() {
            builder = builder.plugin(
                tauri_plugin_window_state::Builder::default()
                    .with_state_flags(
                        tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::VISIBLE,
                    )
                    .build(),
            );
        }
    }

    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::new(config, self_test.clone()))
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::app_ready,
            commands::set_theme,
            commands::set_language,
            commands::activity,
            commands::lock,
            commands::quit,
            commands::suggest_vault_path,
            commands::pick_new_vault_path,
            commands::pick_vault_file,
            commands::select_vault,
            commands::forget_recent_vault,
            commands::create_vault,
            commands::unlock,
            commands::recover_begin,
            commands::recover_finish,
            commands::recover_cancel,
            commands::recovery_key_copy,
            commands::recovery_key_save,
            commands::recovery_key_done,
            commands::change_master_password,
            commands::new_recovery_key,
            commands::vault_state,
            commands::entry_detail,
            commands::reveal,
            commands::copy_secret,
            commands::copy_text,
            commands::totp_code,
            commands::entry_for_edit,
            commands::save_entry,
            commands::archive_entries,
            commands::restore_entries,
            commands::wifi_qr,
            commands::set_favorite,
            commands::move_entries,
            commands::add_folder,
            commands::rename_folder,
            commands::delete_folder,
            commands::rename_tag,
            commands::delete_tag,
            commands::password_history,
            commands::rate_password,
            commands::check_master_password,
            commands::parse_totp,
            commands::scan_qr,
            commands::generate,
            commands::generator_defaults,
            commands::security_report,
            commands::update_settings,
            commands::import_pick,
            commands::import_commit,
            commands::import_cancel,
            commands::verify_master_password,
            commands::export_csv,
            commands::merge_pick,
            commands::merge_unlock,
            commands::merge_apply,
            commands::merge_cancel,
            commands::backup_copy,
            commands::snooze_backup_reminder,
            commands::open_backups_folder,
            commands::open_data_folder,
            commands::open_url,
            commands::self_test_report,
        ])
        .setup(move |app| {
            let mut window = tauri::WebviewWindowBuilder::from_config(app.handle(), &app.config().app.windows[0])?;
            if let Some(root) = config::portable_root() {
                // The WebView's own data (cache, local storage) stays next to the app too.
                window = window.data_directory(root.join("Data").join("WebView"));
            }
            window.build()?;
            let handle = app.handle().clone();
            platform::watch_session_lock(&handle);
            state::start_auto_lock(handle.clone());
            // Show the window even if the page never reports that it is ready.
            let fallback = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                show_main_window(&fallback);
            });
            if let Some(test) = self_test {
                selftest::start(handle, test);
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Resized(_) => {
                if window.is_minimized().unwrap_or(false) {
                    state::on_minimized(window.app_handle());
                }
            }
            WindowEvent::CloseRequested { .. } => state::lock_vault(window.app_handle(), None),
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while starting PwMan");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<AppState>().clipboard.clear_if_ours();
        }
    });
}
