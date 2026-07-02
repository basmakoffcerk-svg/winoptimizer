// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Отключаем GPU-ускорение для WebView2 для совместимости с любыми видеодрайверами (Safe Mode / чистая ОС)
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "--disable-gpu");
    
    tauri_app_lib::run()
}
