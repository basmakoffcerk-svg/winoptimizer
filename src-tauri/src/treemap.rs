use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FileNode {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub extension: String,
}

// Рекурсивный сбор файлов
fn collect_files(path: &Path, files: &mut Vec<FileNode>) {
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if let Ok(metadata) = entry.metadata() {
                if metadata.is_file() {
                    let size_bytes = metadata.len();
                    
                    // Получаем расширение
                    let extension = entry_path.extension()
                        .map(|ext| ext.to_string_lossy().to_string().to_lowercase())
                        .unwrap_or_default();

                    files.push(FileNode {
                        name: entry_path.file_name().unwrap_or_default().to_string_lossy().to_string(),
                        path: entry_path.to_string_lossy().to_string(),
                        size_bytes,
                        extension,
                    });
                } else if metadata.is_dir() {
                    // Рекурсивный обход папок (пропускаем скрытые/системные папки на Windows/macOS для стабильности)
                    let folder_name = entry_path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    if folder_name.starts_with('.') || folder_name == "$RECYCLE.BIN" || folder_name == "System Volume Information" {
                        continue;
                    }
                    collect_files(&entry_path, files);
                }
            }
        }
    }
}

#[tauri::command]
pub fn get_disk_tree(root_path: String) -> Result<Vec<FileNode>, String> {
    let path = Path::new(&root_path);
    if !path.exists() {
        return Err("Путь не существует".to_string());
    }

    let mut files = Vec::new();
    collect_files(path, &mut files);

    // Сортируем файлы по размеру по убыванию
    files.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));

    // Ограничиваем список первыми 300 крупнейшими файлами,
    // чтобы не перегружать отрисовку во фронтенде и показать только самое важное.
    files.truncate(300);

    Ok(files)
}
