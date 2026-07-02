use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ContextMenuItem {
    pub id: String,
    pub name: String,
    pub registry_path: String,
    pub is_enabled: bool,
}

// Windows-реализация
#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use winreg::enums::*;
    use winreg::RegKey;

    pub fn scan_menu() -> Vec<ContextMenuItem> {
        let mut items = Vec::new();
        let hkcr = RegKey::predefined(HKEY_CLASSES_ROOT);

        // 1. Сканируем обработчики для всех файлов (*\shellex\ContextMenuHandlers)
        if let Ok(handlers) = hkcr.open_subkey_with_flags("*\\shellex\\ContextMenuHandlers", KEY_READ) {
            for name_res in handlers.enum_keys().flatten() {
                let name = name_res.clone();
                let is_enabled = !name.starts_with('-');
                
                // Убираем минус для чистого названия в UI
                let display_name = if !is_enabled {
                    name[1..].to_string()
                } else {
                    name.clone()
                };

                // Пропускаем стандартные важные элементы Windows
                if display_name == "WorkFolders" || display_name == "Sharing" || display_name == "OpenWith" {
                    continue;
                }

                items.push(ContextMenuItem {
                    id: format!("file_handler_{}", display_name),
                    name: display_name,
                    registry_path: format!("HKCR\\*\\shellex\\ContextMenuHandlers\\{}", name),
                    is_enabled,
                });
            }
        }

        // 2. Сканируем элементы фона рабочего стола (Directory\Background\shell)
        if let Ok(shell_key) = hkcr.open_subkey_with_flags("Directory\\Background\\shell", KEY_READ) {
            for name_res in shell_key.enum_keys().flatten() {
                let name = name_res.clone();
                let is_enabled = !name.starts_with('-');
                
                let display_name = if !is_enabled {
                    name[1..].to_string()
                } else {
                    name.clone()
                };

                // Читаем значение по умолчанию (отображаемое имя в меню), если оно есть
                let mut ui_name = display_name.clone();
                if let Ok(subkey) = shell_key.open_subkey(&name) {
                    if let Ok(val) = subkey.get_value::<String, _>("") {
                        if !val.trim().is_empty() {
                            ui_name = val;
                        }
                    }
                }

                // Пропускаем стандартные системные вещи
                if display_name == "cmd" || display_name == "powershell" || display_name == "AnyCode" {
                    continue;
                }

                items.push(ContextMenuItem {
                    id: format!("bg_shell_{}", display_name),
                    name: ui_name,
                    registry_path: format!("HKCR\\Directory\\Background\\shell\\{}", name),
                    is_enabled,
                });
            }
        }

        items
    }

    pub fn toggle_menu_item(item: &ContextMenuItem, enable: bool) -> Result<(), String> {
        let hkcr = RegKey::predefined(HKEY_CLASSES_ROOT);

        // Разбираем путь реестра: "HKCR\\*\\shellex\\ContextMenuHandlers\\WinRAR"
        let parts: Vec<&str> = item.registry_path.split('\\').collect();
        if parts.len() < 2 {
            return Err("Неверный формат пути реестра".to_string());
        }

        // Собираем путь к родительскому разделу
        // Например: "*\\shellex\\ContextMenuHandlers"
        let parent_path = parts[1..parts.len() - 1].join("\\");
        let current_key_name = parts[parts.len() - 1];

        // Имя с минусом или без
        let clean_key_name = if current_key_name.starts_with('-') {
            &current_key_name[1..]
        } else {
            current_key_name
        };

        let target_key_name = if enable {
            clean_key_name.to_string()
        } else {
            format!("-{}", clean_key_name)
        };

        // Если имя не изменилось, ничего не делаем
        if current_key_name == target_key_name {
            return Ok(());
        }

        // Открываем родительский раздел для переименования подраздела
        let parent_key = hkcr.open_subkey_with_flags(&parent_path, KEY_WRITE)
            .map_err(|e| format!("Не удалось открыть раздел реестра: {}", e))?;

        // Переименовываем ключ
        parent_key.rename_subkey(current_key_name, &target_key_name)
            .map_err(|e| format!("Не удалось переименовать раздел контекстного меню: {}", e))?;

        Ok(())
    }
}

// macOS-реализация (Mock-данные)
#[cfg(not(target_os = "windows"))]
mod mock_impl {
    use super::*;

    pub fn scan_menu() -> Vec<ContextMenuItem> {
        vec![
            ContextMenuItem {
                id: "winrar".to_string(),
                name: "WinRAR (добавить в архив)".to_string(),
                registry_path: "HKCR\\*\\shellex\\ContextMenuHandlers\\WinRAR".to_string(),
                is_enabled: true,
            },
            ContextMenuItem {
                id: "vscode".to_string(),
                name: "Открыть в VS Code".to_string(),
                registry_path: "HKCR\\Directory\\Background\\shell\\VSCode".to_string(),
                is_enabled: true,
            },
            ContextMenuItem {
                id: "kaspersky".to_string(),
                name: "Сканировать с помощью Kaspersky".to_string(),
                registry_path: "HKCR\\*\\shellex\\ContextMenuHandlers\\-Kaspersky".to_string(),
                is_enabled: false,
            },
            ContextMenuItem {
                id: "skype".to_string(),
                name: "Поделиться через Skype".to_string(),
                registry_path: "HKCR\\*\\shellex\\ContextMenuHandlers\\Skype".to_string(),
                is_enabled: true,
            }
        ]
    }

    pub fn toggle_menu_item(_item: &ContextMenuItem, _enable: bool) -> Result<(), String> {
        // На macOS просто возвращаем Ok
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win_impl::*;

#[cfg(not(target_os = "windows"))]
pub use mock_impl::*;

#[tauri::command]
pub fn get_context_menu_items() -> Vec<ContextMenuItem> {
    scan_menu()
}

#[tauri::command]
pub fn toggle_context_menu(item: ContextMenuItem, enable: bool) -> Result<(), String> {
    toggle_menu_item(&item, enable)
}
