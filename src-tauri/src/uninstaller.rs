use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub uninstall_string: String,
    pub install_location: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppLeftover {
    pub path: String,
    pub leftover_type: String, // "File" | "Directory" | "RegistryKey"
    pub size_bytes: u64,
}

// Windows-реализация
#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use winreg::enums::*;
    use winreg::RegKey;
    use std::process::Command;
    use std::path::{Path, PathBuf};

    pub fn get_apps() -> Vec<InstalledApp> {
        let mut apps = Vec::new();
        let targets = vec![
            (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
            (HKEY_LOCAL_MACHINE, "SOFTWARE\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
            (HKEY_CURRENT_USER, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        ];

        for (root, path) in targets {
            let root_key = RegKey::predef(root);
            if let Ok(uninstall_key) = root_key.open_subkey_with_flags(path, KEY_READ) {
                for name_res in uninstall_key.enum_keys() {
                    if let Ok(subkey_name) = name_res {
                        if let Ok(subkey) = uninstall_key.open_subkey_with_flags(&subkey_name, KEY_READ) {
                            let display_name: String = subkey.get_value("DisplayName").unwrap_or_default();
                            if display_name.trim().is_empty() {
                                continue;
                            }
                            
                            // Пропускаем обновления системы
                            if display_name.contains("KB") && display_name.contains("Security Update") {
                                continue;
                            }

                            let version: String = subkey.get_value("DisplayVersion").unwrap_or_default();
                            let publisher: String = subkey.get_value("Publisher").unwrap_or_default();
                            let uninstall_string: String = subkey.get_value("UninstallString").unwrap_or_default();
                            let install_location: String = subkey.get_value("InstallLocation").unwrap_or_default();

                            if uninstall_string.trim().is_empty() {
                                continue;
                            }

                            apps.push(InstalledApp {
                                id: format!("{}_{}", subkey_name, display_name.replace(" ", "_")),
                                name: display_name,
                                version,
                                publisher,
                                uninstall_string,
                                install_location,
                            });
                        }
                    }
                }
            }
        }

        // Сортируем по имени
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        // Убираем дубликаты (иногда приложения регистрируются и в 32, и в 64 бит)
        apps.dedup_by(|a, b| a.name == b.name);

        apps
    }

    pub fn run_uninstall(uninstall_str: &str) -> Result<(), String> {
        let raw_str = uninstall_str.trim().to_string();
        if raw_str.is_empty() {
            return Err("Пустая строка деинсталляции".to_string());
        }

        // Парсинг строки запуска
        let parts = shell_words::split(&raw_str)
            .map_err(|_| "Не удалось распарсить команду удаления".to_string())?;

        if parts.is_empty() {
            return Err("Некорректная команда удаления".to_string());
        }

        let cmd = &parts[0];
        let args = &parts[1..];

        let mut child = Command::new(cmd)
            .args(args)
            .spawn()
            .map_err(|e| format!("Не удалось запустить деинсталлятор {}: {}", cmd, e))?;

        let status = child.wait()
            .map_err(|e| format!("Ошибка при ожидании завершения деинсталлятора: {}", e))?;

        if status.success() {
            Ok(())
        } else {
            Err(format!("Деинсталлятор завершился с кодом ошибки: {:?}", status.code()))
        }
    }

    pub fn find_app_leftovers(app: &InstalledApp) -> Vec<AppLeftover> {
        let mut leftovers = Vec::new();
        let app_name_lower = app.name.to_lowercase();
        let publisher_lower = app.publisher.to_lowercase();

        // Проверяем, есть ли папка установки и жива ли она
        if !app.install_location.is_empty() {
            let path = Path::new(&app.install_location);
            if path.exists() && path.is_dir() {
                let size = get_dir_size(path);
                leftovers.push(AppLeftover {
                    path: app.install_location.clone(),
                    leftover_type: "Directory".to_string(),
                    size_bytes: size,
                });
            }
        }

        // Сканируем стандартные пути AppData и Program Files на папки с похожими именами
        let mut scan_roots = Vec::new();
        if let Ok(appdata) = std::env::var("APPDATA") {
            scan_roots.push(PathBuf::from(appdata));
        }
        if let Ok(localappdata) = std::env::var("LOCALAPPDATA") {
            scan_roots.push(PathBuf::from(localappdata));
        }
        scan_roots.push(PathBuf::from("C:\\Program Files"));
        scan_roots.push(PathBuf::from("C:\\Program Files (x86)"));

        for root in scan_roots {
            if !root.exists() || !root.is_dir() {
                continue;
            }
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let folder_name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let folder_name_lower = folder_name.to_lowercase();

                    // Если имя папки совпадает с именем приложения или издателя
                    let is_match = (!app_name_lower.is_empty() && folder_name_lower.contains(&app_name_lower)) || 
                                   (!publisher_lower.is_empty() && folder_name_lower == publisher_lower);

                    // Исключение: не добавляем саму корневую папку установки (если она совпадает с тем, что выше)
                    if is_match && path.to_string_lossy() != app.install_location {
                        let size = get_dir_size(&path);
                        leftovers.push(AppLeftover {
                            path: path.to_string_lossy().to_string(),
                            leftover_type: "Directory".to_string(),
                            size_bytes: size,
                        });
                    }
                }
            }
        }

        // Сканируем реестр на наличие разделов Software\<AppName> и Software\<Publisher>
        let registry_roots = vec![HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE];
        for root in registry_roots {
            let root_name = if root == HKEY_CURRENT_USER { "HKCU" } else { "HKLM" };
            let root_key = RegKey::predef(root);
            
            if let Ok(software_key) = root_key.open_subkey_with_flags("Software", KEY_READ) {
                for name_res in software_key.enum_keys().flatten() {
                    let subkey_name_lower = name_res.to_lowercase();
                    let is_match = (!app_name_lower.is_empty() && subkey_name_lower.contains(&app_name_lower)) ||
                                   (!publisher_lower.is_empty() && subkey_name_lower == publisher_lower);

                    if is_match {
                        leftovers.push(AppLeftover {
                            path: format!("{}\\{}\\Software\\{}", root_name, if root == HKEY_CURRENT_USER { "HKCU" } else { "HKLM" }, name_res),
                            leftover_type: "RegistryKey".to_string(),
                            size_bytes: 0, // Размер ключа в реестре условно 0
                        });
                    }
                }
            }
        }

        leftovers
    }

    pub fn delete_leftover_item(item: &AppLeftover) -> Result<(), String> {
        match item.leftover_type.as_str() {
            "File" => {
                let path = Path::new(&item.path);
                if path.exists() {
                    std::fs::remove_file(path).map_err(|e| e.to_string())?;
                }
            }
            "Directory" => {
                let path = Path::new(&item.path);
                if path.exists() {
                    std::fs::remove_dir_all(path).map_err(|e| e.to_string())?;
                }
            }
            "RegistryKey" => {
                // Разбор пути реестра: "HKCU\\HKCU\\Software\\Subkey"
                let parts: Vec<&str> = item.path.split('\\').collect();
                if parts.len() < 4 {
                    return Err("Неверный формат пути реестра".to_string());
                }
                let root_str = parts[0];
                let root = if root_str == "HKCU" {
                    RegKey::predef(HKEY_CURRENT_USER)
                } else if root_str == "HKLM" {
                    RegKey::predef(HKEY_LOCAL_MACHINE)
                } else {
                    return Err("Неизвестный корневой раздел реестра".to_string());
                };

                // Собираем путь подраздела ("Software\\Subkey")
                let subkey_path = parts[2..].join("\\");
                
                // Чтобы удалить подраздел реестра, нужно открыть родительский ключ
                // Родительский ключ в нашем случае — "Software"
                if let Ok(software_key) = root.open_subkey_with_flags("Software", KEY_WRITE) {
                    let target_key = &parts[parts.len() - 1];
                    software_key.delete_subkey_all(target_key)
                        .map_err(|e| format!("Не удалось удалить ключ реестра {}: {}", item.path, e))?;
                }
            }
            _ => return Err("Неизвестный тип остатка".to_string()),
        }
        Ok(())
    }

    fn get_dir_size(path: &Path) -> u64 {
        let mut size = 0;
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                let entry_path = entry.path();
                if let Ok(metadata) = entry.metadata() {
                    if metadata.is_file() {
                        size += metadata.len();
                    } else if metadata.is_dir() {
                        size += get_dir_size(&entry_path);
                    }
                }
            }
        }
        size
    }
}

// macOS-реализация (Mock-данные)
#[cfg(not(target_os = "windows"))]
mod mock_impl {
    use super::*;

    pub fn get_apps() -> Vec<InstalledApp> {
        vec![
            InstalledApp {
                id: "discord_app".to_string(),
                name: "Discord".to_string(),
                version: "1.0.9004".to_string(),
                publisher: "Discord Inc.".to_string(),
                uninstall_string: "/Applications/Discord.app/uninstall".to_string(),
                install_location: "/Applications/Discord.app".to_string(),
            },
            InstalledApp {
                id: "chrome_app".to_string(),
                name: "Google Chrome".to_string(),
                version: "126.0.6478.127".to_string(),
                publisher: "Google LLC".to_string(),
                uninstall_string: "/Applications/Google Chrome.app/uninstall".to_string(),
                install_location: "/Applications/Google Chrome.app".to_string(),
            },
            InstalledApp {
                id: "spotify_app".to_string(),
                name: "Spotify".to_string(),
                version: "1.2.37.701".to_string(),
                publisher: "Spotify AB".to_string(),
                uninstall_string: "/Applications/Spotify.app/uninstall".to_string(),
                install_location: "/Applications/Spotify.app".to_string(),
            },
            InstalledApp {
                id: "steam_app".to_string(),
                name: "Steam Gaming Client".to_string(),
                version: "2.10.91".to_string(),
                publisher: "Valve Corporation".to_string(),
                uninstall_string: "/Applications/Steam.app/uninstall".to_string(),
                install_location: "/Applications/Steam.app".to_string(),
            },
            InstalledApp {
                id: "telegram_app".to_string(),
                name: "Telegram Desktop".to_string(),
                version: "5.1.7".to_string(),
                publisher: "Telegram FZ-LLC".to_string(),
                uninstall_string: "/Applications/Telegram.app/uninstall".to_string(),
                install_location: "/Applications/Telegram.app".to_string(),
            },
        ]
    }

    pub fn run_uninstall(_uninstall_str: &str) -> Result<(), String> {
        // Имитируем удаление (пауза 2 секунды)
        std::thread::sleep(std::time::Duration::from_secs(2));
        Ok(())
    }

    pub fn find_app_leftovers(app: &InstalledApp) -> Vec<AppLeftover> {
        let app_name = app.name.replace(" ", "");
        vec![
            AppLeftover {
                path: format!("/Users/sergei/Library/Application Support/{}", app_name),
                leftover_type: "Directory".to_string(),
                size_bytes: 48201920, // ~46 MB
            },
            AppLeftover {
                path: format!("/Users/sergei/Library/Caches/com.client.{}", app_name.to_lowercase()),
                leftover_type: "Directory".to_string(),
                size_bytes: 1284092, // ~1.2 MB
            },
            AppLeftover {
                path: format!("/Users/sergei/Library/Preferences/com.client.{}.plist", app_name.to_lowercase()),
                leftover_type: "File".to_string(),
                size_bytes: 4096, // 4 KB
            },
            AppLeftover {
                path: format!("HKCU\\Software\\{}", app_name),
                leftover_type: "RegistryKey".to_string(),
                size_bytes: 0,
            }
        ]
    }

    pub fn delete_leftover_item(_item: &AppLeftover) -> Result<(), String> {
        // Имитируем удаление
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win_impl::*;

#[cfg(not(target_os = "windows"))]
pub use mock_impl::*;

#[tauri::command]
pub fn get_installed_apps() -> Vec<InstalledApp> {
    get_apps()
}

#[tauri::command]
pub fn uninstall_app(uninstall_string: String) -> Result<(), String> {
    run_uninstall(&uninstall_string)
}

#[tauri::command]
pub fn scan_app_leftovers(app: InstalledApp) -> Vec<AppLeftover> {
    find_app_leftovers(&app)
}

#[tauri::command]
pub fn clean_app_leftovers(items: Vec<AppLeftover>) -> Result<u32, String> {
    let mut deleted_count = 0;
    for item in items {
        if delete_leftover_item(&item).is_ok() {
            deleted_count += 1;
        }
    }
    Ok(deleted_count)
}
