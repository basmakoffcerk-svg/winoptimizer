use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InstallerApp {
    pub name: String,
    pub file: String,
    pub args: String,
    pub description: String,
    pub is_file_present: bool,
}

// Получаем путь к папке installers рядом с исполняемым файлом
fn get_installers_path() -> PathBuf {
    let mut exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    exe_path.pop(); // удаляем имя exe
    exe_path.join("installers")
}

// Создаем демонстрационную структуру папок, если папка installers пуста
fn create_demo_structure(installers_dir: &Path) {
    let demo_dirs = vec![
        ("Driver Booster", "driver_booster.exe", "/sp- /verysilent /norestart", "Утилита для автоматического обновления системных драйверов в один клик. Положите файл driver_booster.exe в эту папку."),
        ("Google Chrome Setup", "chrome_installer.exe", "/silent /install", "Популярный браузер от компании Google. Положите файл chrome_installer.exe в эту папку."),
        ("7-Zip Archiver", "7z_setup.exe", "/S", "Бесплатный архиватор файлов с открытым исходным кодом. Положите файл 7z_setup.exe в эту папку."),
        ("LibreOffice Pack", "libreoffice_setup.msi", "/qn /norestart", "Бесплатный офисный пакет, альтернатива MS Office. Положите файл libreoffice_setup.msi в эту папку.")
    ];

    for (name, file_name, args, desc) in demo_dirs {
        let app_dir = installers_dir.join(name);
        if fs::create_dir_all(&app_dir).is_ok() {
            let _ = fs::write(app_dir.join("args.txt"), args);
            let _ = fs::write(app_dir.join("desc.txt"), desc);
            // Создаем пустой mock-файл на macOS, чтобы пользователь сразу видел, как это выглядит в UI при наличии файлов
            if cfg!(not(target_os = "windows")) {
                let _ = fs::write(app_dir.join(file_name), "");
            }
        }
    }
}

#[tauri::command]
pub fn get_installer_apps() -> Result<Vec<InstallerApp>, String> {
    let installers_dir = get_installers_path();
    
    // Создаем папку, если она не существует
    if !installers_dir.exists() {
        let _ = fs::create_dir_all(&installers_dir);
    }

    // Проверяем, есть ли подпапки в каталоге. Если папка пуста — создаем демонстрационную структуру
    let mut has_subdirs = false;
    if let Ok(entries) = fs::read_dir(&installers_dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                has_subdirs = true;
                break;
            }
        }
    }

    if !has_subdirs {
        create_demo_structure(&installers_dir);
    }

    let mut apps = Vec::new();

    // Сканируем подпапки
    if let Ok(entries) = fs::read_dir(&installers_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }

            // Название программы — имя папки
            let app_name = path.file_name().unwrap_or_default().to_string_lossy().to_string();

            // Ищем первый .exe или .msi файл в этой папке
            let mut installer_file = String::new();
            let mut is_file_present = false;

            if let Ok(subentries) = fs::read_dir(&path) {
                for subentry in subentries.flatten() {
                    let subpath = subentry.path();
                    if subpath.is_file() {
                        if let Some(ext) = subpath.extension() {
                            let ext_str = ext.to_string_lossy().to_lowercase();
                            if ext_str == "exe" || ext_str == "msi" {
                                installer_file = subpath.file_name().unwrap_or_default().to_string_lossy().to_string();
                                is_file_present = true;
                                break;
                            }
                        }
                    }
                }
            }

            // Если файл не найден, ставим имя заглушки для отображения в UI
            if installer_file.is_empty() {
                installer_file = "setup.exe".to_string();
            }

            // Читаем аргументы запуска
            let args_file = path.join("args.txt");
            let args = if args_file.exists() {
                fs::read_to_string(&args_file).unwrap_or_default().trim().to_string()
            } else {
                // Автоопределение аргументов по типу инсталлятора
                if installer_file.ends_with(".msi") {
                    "/qn /norestart".to_string()
                } else if installer_file.contains("7z") {
                    "/S".to_string()
                } else {
                    "/S /silent /verysilent".to_string() // Общие дефолтные тихие ключи
                }
            };

            // Читаем описание программы
            let desc_file = path.join("desc.txt");
            let description = if desc_file.exists() {
                fs::read_to_string(&desc_file).unwrap_or_default().trim().to_string()
            } else {
                format!("Автоматически обнаружен установщик в папке installers/{}. Положите файл установщика в неё.", app_name)
            };

            apps.push(InstallerApp {
                name: app_name,
                file: installer_file,
                args,
                description,
                is_file_present,
            });
        }
    }

    // Сортируем программы по имени
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(apps)
}

#[tauri::command]
pub fn run_installer(file_name: String, args: String) -> Result<(), String> {
    let installers_dir = get_installers_path();

    // Так как файл теперь лежит в подпапке программы, нам нужно найти его путь.
    // Ищем файл file_name во всех подпапках installers/
    let mut file_path = PathBuf::new();
    let mut file_found = false;

    if let Ok(entries) = fs::read_dir(&installers_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let target = path.join(&file_name);
                if target.exists() && target.is_file() {
                    file_path = target;
                    file_found = true;
                    break;
                }
            }
        }
    }

    if !file_found {
        return Err(format!("Файл установщика {} не найден в подпапках папки installers", file_name));
    }

    // На macOS имитируем установку для тестирования
    if cfg!(not(target_os = "windows")) {
        std::thread::sleep(std::time::Duration::from_secs(3));
        return Ok(());
    }

    // Разбираем аргументы
    let parts = shell_words::split(&args).unwrap_or_default();

    // Запускаем установщик в фоновом режиме
    let status = Command::new(&file_path)
        .args(&parts)
        .status()
        .map_err(|e| format!("Не удалось запустить установщик {}: {}", file_name, e))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("Установка завершилась с кодом ошибки: {:?}", status.code()))
    }
}
