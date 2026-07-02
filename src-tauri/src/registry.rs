use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct RegistryIssue {
    pub id: String,
    pub key_path: String,
    pub value_name: String,
    pub description: String,
    pub issue_type: String, // "missing_file", "obsolete_software", "invalid_association"
}

// Windows-реализация
#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use winreg::enums::*;
    use winreg::RegKey;
    use std::process::Command;
    use std::path::Path;

    pub fn scan() -> Vec<RegistryIssue> {
        let mut issues = Vec::new();

        // 1. Сканируем автозагрузку пользователя
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(run_key) = hkcu.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            KEY_READ,
        ) {
            for val in run_key.enum_values().flatten() {
                let name = val.0;
                let value_str = val.1.to_string();
                
                // Простейший парсинг пути к файлу (убираем кавычки и аргументы)
                let clean_path = extract_clean_path(&value_str);
                if !clean_path.is_empty() && !Path::new(&clean_path).exists() {
                    issues.push(RegistryIssue {
                        id: format!("hkcu_run_{}", name),
                        key_path: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
                        value_name: name,
                        description: format!("Файл автозагрузки не найден: {}", clean_path),
                        issue_type: "missing_file".to_string(),
                    });
                }
            }
        }

        // 2. Сканируем системную автозагрузку
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(run_key) = hklm.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            KEY_READ,
        ) {
            for val in run_key.enum_values().flatten() {
                let name = val.0;
                let value_str = val.1.to_string();
                
                let clean_path = extract_clean_path(&value_str);
                if !clean_path.is_empty() && !Path::new(&clean_path).exists() {
                    issues.push(RegistryIssue {
                        id: format!("hklm_run_{}", name),
                        key_path: "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
                        value_name: name,
                        description: format!("Файл автозагрузки не найден: {}", clean_path),
                        issue_type: "missing_file".to_string(),
                    });
                }
            }
        }

        // 3. Сканируем Shared DLLs (общие DLL, которых нет на диске)
        if let Ok(shared_dlls) = hklm.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\SharedDlls",
            KEY_READ,
        ) {
            for val in shared_dlls.enum_values().flatten() {
                let dll_path = val.0;
                if !Path::new(&dll_path).exists() {
                    issues.push(RegistryIssue {
                        id: format!("shared_dll_{}", dll_path.replace("\\", "_")),
                        key_path: "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\SharedDlls".to_string(),
                        value_name: dll_path.clone(),
                        description: format!("Отсутствует общая DLL: {}", dll_path),
                        issue_type: "missing_file".to_string(),
                    });
                }
            }
        }

        issues
    }

    pub fn backup_key(key_path: &str, backup_file_path: &str) -> Result<(), String> {
        // Запуск reg.exe для экспорта ветки реестра
        let output = Command::new("reg")
            .args(&["export", key_path, backup_file_path, "/y"])
            .output()
            .map_err(|e| e.to_string())?;

        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).to_string())
        }
    }

    pub fn fix_issue(issue: &RegistryIssue) -> Result<(), String> {
        let root_key = if issue.key_path.starts_with("HKCU") {
            RegKey::predef(HKEY_CURRENT_USER)
        } else if issue.key_path.starts_with("HKLM") {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        } else {
            return Err("Unknown registry root".to_string());
        };

        // Отсекаем корневой ключ от пути
        let subkey_path = if issue.key_path.starts_with("HKCU\\") {
            &issue.key_path[5..]
        } else if issue.key_path.starts_with("HKLM\\") {
            &issue.key_path[5..]
        } else {
            &issue.key_path
        };

        let key = root_key
            .open_subkey_with_flags(subkey_path, KEY_WRITE)
            .map_err(|e| format!("Не удалось открыть ключ реестра: {}", e))?;

        key.delete_value(&issue.value_name)
            .map_err(|e| format!("Не удалось удалить значение: {}", e))?;

        Ok(())
    }

    fn extract_clean_path(raw_value: &str) -> String {
        let mut path = raw_value.trim().to_string();
        if path.starts_with('"') {
            // Если путь в кавычках, находим закрывающую кавычку
            if let Some(end_idx) = path[1..].find('"') {
                path = path[1..end_idx + 1].to_string();
            }
        } else {
            // Иначе берем до первого пробела (могут быть аргументы запуска)
            if let Some(space_idx) = path.find(' ') {
                path = path[..space_idx].to_string();
            }
        }
        path
    }
}

// macOS-реализация (Mock-данные)
#[cfg(not(target_os = "windows"))]
mod mock_impl {
    use super::*;

    pub fn scan() -> Vec<RegistryIssue> {
        vec![
            RegistryIssue {
                id: "mock_1".to_string(),
                key_path: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
                value_name: "OldMessenger".to_string(),
                description: "Файл автозагрузки не найден: C:\\Program Files\\OldMessenger\\messenger.exe".to_string(),
                issue_type: "missing_file".to_string(),
            },
            RegistryIssue {
                id: "mock_2".to_string(),
                key_path: "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\SharedDlls".to_string(),
                value_name: "C:\\Windows\\System32\\old_helper.dll".to_string(),
                description: "Отсутствует общая DLL: C:\\Windows\\System32\\old_helper.dll".to_string(),
                issue_type: "missing_file".to_string(),
            },
            RegistryIssue {
                id: "mock_3".to_string(),
                key_path: "HKCU\\Software\\Classes\\.old_ext".to_string(),
                value_name: "".to_string(),
                description: "Неверная ассоциация расширения файла: .old_ext указывает на несуществующий тип файла".to_string(),
                issue_type: "invalid_association".to_string(),
            },
            RegistryIssue {
                id: "mock_4".to_string(),
                key_path: "HKLM\\Software\\MyDeletedApp".to_string(),
                value_name: "InstallPath".to_string(),
                description: "Устаревшая запись установленного ПО для удаленного приложения MyDeletedApp".to_string(),
                issue_type: "obsolete_software".to_string(),
            }
        ]
    }

    pub fn backup_key(_key_path: &str, _backup_file_path: &str) -> Result<(), String> {
        // На macOS просто имитируем успешный экспорт
        Ok(())
    }

    pub fn fix_issue(_issue: &RegistryIssue) -> Result<(), String> {
        // На macOS просто имитируем успешное исправление
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win_impl::*;

#[cfg(not(target_os = "windows"))]
pub use mock_impl::*;

#[tauri::command]
pub fn scan_registry_issues() -> Vec<RegistryIssue> {
    scan()
}

#[tauri::command]
pub fn fix_registry_issues(issues: Vec<RegistryIssue>, backup_dir: String) -> Result<u32, String> {
    let mut fixed_count = 0;
    
    let backup_path = if backup_dir.is_empty() {
        std::env::temp_dir()
    } else {
        std::path::PathBuf::from(backup_dir)
    };

    // Создаем резервные копии уникальных разделов реестра
    let mut backed_up_keys = Vec::new();
    for issue in &issues {
        if !backed_up_keys.contains(&issue.key_path) {
            let safe_name = issue.key_path.replace("\\", "_").replace(":", "_");
            let backup_file = backup_path.join(format!("{}.reg", safe_name));
            let backup_file_str = backup_file.to_string_lossy();
            
            // Запускаем бэкап
            if let Err(e) = backup_key(&issue.key_path, &backup_file_str) {
                // Если не удалось сделать бэкап, логируем, но продолжаем (или останавливаемся в зависимости от требований)
                println!("Не удалось сделать бэкап {}: {}", issue.key_path, e);
            } else {
                backed_up_keys.push(issue.key_path.clone());
            }
        }
    }

    // Исправляем ошибки
    for issue in issues {
        if fix_issue(&issue).is_ok() {
            fixed_count += 1;
        }
    }

    Ok(fixed_count)
}
