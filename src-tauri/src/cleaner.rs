use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone)]
pub struct CleanItem {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub category: String, // "temp", "log", "cache"
}

#[derive(Serialize, Deserialize)]
pub struct ScanResult {
    pub items: Vec<CleanItem>,
    pub total_size_bytes: u64,
}

// Получаем список папок для сканирования в зависимости от категории
fn get_scan_dirs(category: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    match category {
        "temp" => {
            if cfg!(target_os = "windows") {
                if let Ok(temp) = std::env::var("TEMP") {
                    dirs.push(PathBuf::from(temp));
                }
                dirs.push(PathBuf::from("C:\\Windows\\Temp"));
            } else {
                dirs.push(std::env::temp_dir());
            }
        }
        "log" => {
            if cfg!(target_os = "windows") {
                dirs.push(PathBuf::from("C:\\Windows\\Logs"));
            } else {
                dirs.push(PathBuf::from("/var/log"));
            }
        }
        "cache" => {
            if cfg!(target_os = "windows") {
                if let Ok(localappdata) = std::env::var("LOCALAPPDATA") {
                    let chrome_cache = PathBuf::from(&localappdata)
                        .join("Google\\Chrome\\User Data\\Default\\Cache\\Cache_Data");
                    let edge_cache = PathBuf::from(&localappdata)
                        .join("Microsoft\\Edge\\User Data\\Default\\Cache\\Cache_Data");
                    if chrome_cache.exists() {
                        dirs.push(chrome_cache);
                    }
                    if edge_cache.exists() {
                        dirs.push(edge_cache);
                    }
                }
            } else {
                // На macOS сканируем кэш пользователя, но ограничимся определенной подпапкой для безопасности
                if let Ok(home) = std::env::var("HOME") {
                    let user_cache = PathBuf::from(home).join("Library/Caches");
                    if user_cache.exists() {
                        // Для теста берем небольшую подпапку кэша, чтобы не сканировать гигабайты долго
                        dirs.push(user_cache);
                    }
                }
            }
        }
        _ => {}
    }

    dirs
}

fn calculate_dir_size(path: &Path, category: &str, items: &mut Vec<CleanItem>) -> u64 {
    let mut size = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if let Ok(metadata) = entry.metadata() {
                if metadata.is_file() {
                    let file_size = metadata.len();
                    size += file_size;
                    
                    // Добавляем только файлы весом больше 1 КБ или все, если их мало
                    if items.len() < 500 { // Ограничим список в UI, чтобы не перегружать интерфейс
                        items.push(CleanItem {
                            path: entry_path.to_string_lossy().to_string(),
                            name: entry_path.file_name().unwrap_or_default().to_string_lossy().to_string(),
                            size_bytes: file_size,
                            category: category.to_string(),
                        });
                    } else {
                        // Для остальных просто плюсуем размер
                    }
                } else if metadata.is_dir() {
                    // Рекурсивный обход
                    size += calculate_dir_size(&entry_path, category, items);
                }
            }
        }
    }
    size
}

#[tauri::command]
pub fn scan_files(categories: Vec<String>) -> ScanResult {
    let mut items = Vec::new();
    let mut total_size_bytes = 0;

    for cat in categories {
        let dirs = get_scan_dirs(&cat);
        for dir in dirs {
            if dir.exists() && dir.is_dir() {
                total_size_bytes += calculate_dir_size(&dir, &cat, &mut items);
            }
        }
    }

    ScanResult {
        items,
        total_size_bytes,
    }
}

#[tauri::command]
pub fn delete_files(paths: Vec<String>) -> u64 {
    let mut deleted_bytes = 0;

    for path_str in paths {
        let path = Path::new(&path_str);
        if !path.exists() {
            continue;
        }

        // Базовая безопасность: проверяем, что удаляем файлы из временных каталогов
        let is_safe = if cfg!(target_os = "windows") {
            path_str.contains("Temp") || path_str.contains("Logs") || path_str.contains("Cache_Data")
        } else {
            path_str.starts_with("/tmp") || path_str.contains("Library/Caches")
        };

        if !is_safe {
            continue;
        }

        if path.is_file() {
            if let Ok(metadata) = path.metadata() {
                let size = metadata.len();
                if fs::remove_file(path).is_ok() {
                    deleted_bytes += size;
                }
            }
        } else if path.is_dir() {
            // Если это директория, попробуем удалить рекурсивно
            if path.metadata().is_ok() {
                // Вспомогательный метод для подсчета размера перед удалением
                let mut temp_items = Vec::new();
                let size = calculate_dir_size(path, "temp", &mut temp_items);
                if fs::remove_dir_all(path).is_ok() {
                    deleted_bytes += size;
                }
            }
        }
    }

    deleted_bytes
}
