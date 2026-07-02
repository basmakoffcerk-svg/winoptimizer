mod sys_info;
mod cleaner;
mod registry;
mod tweaks;
mod uninstaller;
mod treemap;
mod installer;
mod ram;
mod browser_opt;
mod context_menu;

#[tauri::command]
fn close_window(window: tauri::Window) {
    let _ = window.close();
}

#[tauri::command]
fn minimize_window(window: tauri::Window) {
    let _ = window.minimize();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            sys_info::get_system_stats,
            cleaner::scan_files,
            cleaner::delete_files,
            registry::scan_registry_issues,
            registry::fix_registry_issues,
            tweaks::get_tweaks,
            tweaks::apply_tweak,
            uninstaller::get_installed_apps,
            uninstaller::uninstall_app,
            uninstaller::scan_app_leftovers,
            uninstaller::clean_app_leftovers,
            treemap::get_disk_tree,
            installer::get_installer_apps,
            installer::run_installer,
            ram::boost_ram,
            browser_opt::optimize_browsers,
            context_menu::get_context_menu_items,
            context_menu::toggle_context_menu,
            close_window,
            minimize_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
