use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct SystemTweak {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String, // "performance", "privacy", "system"
    pub is_applied: bool,
}

// Windows-реализация
#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use winreg::enums::*;
    use winreg::RegKey;

    pub fn get_tweaks_list() -> Vec<SystemTweak> {
        let mut tweaks = vec![
            SystemTweak {
                id: "fast_shutdown".to_string(),
                name: "Ускорить завершение работы ПК".to_string(),
                description: "Сокращает время ожидания закрытия зависших программ при выключении компьютера с 20 до 2 секунд.".to_string(),
                category: "performance".to_string(),
                is_applied: false,
            },
            SystemTweak {
                id: "disable_telemetry".to_string(),
                name: "Отключить сбор телеметрии".to_string(),
                description: "Отключает отправку диагностических данных и телеметрии Microsoft, снижая фоновую нагрузку на процессор и диск.".to_string(),
                category: "privacy".to_string(),
                is_applied: false,
            },
            SystemTweak {
                id: "disable_wer".to_string(),
                name: "Отключить отчеты об ошибках (WER)".to_string(),
                description: "Отключает встроенную службу отчетов об ошибках Windows, чтобы предотвратить зависания при падении приложений.".to_string(),
                category: "system".to_string(),
                is_applied: false,
            },
            SystemTweak {
                id: "speed_up_menus".to_string(),
                name: "Ускорить появление меню".to_string(),
                description: "Убирает искусственную задержку перед открытием контекстных меню и меню Пуск.".to_string(),
                category: "performance".to_string(),
                is_applied: false,
            },
        ];

        // Проверяем текущее состояние твиков
        let hkcu = RegKey::predefined(HKEY_CURRENT_USER);
        let hklm = RegKey::predefined(HKEY_LOCAL_MACHINE);

        // 1. Быстрое выключение
        if let Ok(desktop_key) = hkcu.open_subkey("Control Panel\\Desktop") {
            if let Ok(val) = desktop_key.get_value::<String, _>("WaitToKillAppTimeout") {
                if val == "2000" {
                    if let Some(t) = tweaks.iter_mut().find(|x| x.id == "fast_shutdown") {
                        t.is_applied = true;
                    }
                }
            }
        }

        // 2. Телеметрия
        if let Ok(telemetry_key) = hklm.open_subkey("SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection") {
            if let Ok(val) = telemetry_key.get_value::<u32, _>("AllowTelemetry") {
                if val == 0 {
                    if let Some(t) = tweaks.iter_mut().find(|x| x.id == "disable_telemetry") {
                        t.is_applied = true;
                    }
                }
            }
        }

        // 3. WER
        if let Ok(wer_key) = hklm.open_subkey("SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting") {
            if let Ok(val) = wer_key.get_value::<u32, _>("Disabled") {
                if val == 1 {
                    if let Some(t) = tweaks.iter_mut().find(|x| x.id == "disable_wer") {
                        t.is_applied = true;
                    }
                }
            }
        }

        // 4. Меню
        if let Ok(desktop_key) = hkcu.open_subkey("Control Panel\\Desktop") {
            if let Ok(val) = desktop_key.get_value::<String, _>("MenuShowDelay") {
                if val == "0" {
                    if let Some(t) = tweaks.iter_mut().find(|x| x.id == "speed_up_menus") {
                        t.is_applied = true;
                    }
                }
            }
        }

        tweaks
    }

    pub fn apply_tweak_impl(tweak_id: &str, enable: bool) -> Result<(), String> {
        let hkcu = RegKey::predefined(HKEY_CURRENT_USER);
        let hklm = RegKey::predefined(HKEY_LOCAL_MACHINE);

        match tweak_id {
            "fast_shutdown" => {
                let (desktop_key, _) = hkcu.create_subkey("Control Panel\\Desktop")
                    .map_err(|e| e.to_string())?;
                if enable {
                    desktop_key.set_value("WaitToKillAppTimeout", &"2000".to_string()).map_err(|e| e.to_string())?;
                    desktop_key.set_value("HungAppTimeout", &"2000".to_string()).map_err(|e| e.to_string())?;
                    
                    // Также для служб (требуются права администратора)
                    if let Ok((system_key, _)) = hklm.create_subkey("SYSTEM\\CurrentControlSet\\Control") {
                        let _ = system_key.set_value("WaitToKillServiceTimeout", &"2000".to_string());
                    }
                } else {
                    desktop_key.set_value("WaitToKillAppTimeout", &"20000".to_string()).map_err(|e| e.to_string())?;
                    desktop_key.set_value("HungAppTimeout", &"5000".to_string()).map_err(|e| e.to_string())?;
                    
                    if let Ok((system_key, _)) = hklm.create_subkey("SYSTEM\\CurrentControlSet\\Control") {
                        let _ = system_key.set_value("WaitToKillServiceTimeout", &"12000".to_string());
                    }
                }
            }
            "disable_telemetry" => {
                let (telemetry_key, _) = hklm.create_subkey("SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection")
                    .map_err(|e| e.to_string())?;
                let val: u32 = if enable { 0 } else { 1 };
                telemetry_key.set_value("AllowTelemetry", &val).map_err(|e| e.to_string())?;
            }
            "disable_wer" => {
                let (wer_key, _) = hklm.create_subkey("SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting")
                    .map_err(|e| e.to_string())?;
                let val: u32 = if enable { 1 } else { 0 };
                wer_key.set_value("Disabled", &val).map_err(|e| e.to_string())?;
            }
            "speed_up_menus" => {
                let (desktop_key, _) = hkcu.create_subkey("Control Panel\\Desktop")
                    .map_err(|e| e.to_string())?;
                let val = if enable { "0".to_string() } else { "400".to_string() };
                desktop_key.set_value("MenuShowDelay", &val).map_err(|e| e.to_string())?;
            }
            _ => return Err("Unknown tweak ID".to_string()),
        }

        Ok(())
    }
}

// macOS-реализация (Mock-данные)
#[cfg(not(target_os = "windows"))]
mod mock_impl {
    use super::*;

    pub fn get_tweaks_list() -> Vec<SystemTweak> {
        vec![
            SystemTweak {
                id: "fast_shutdown".to_string(),
                name: "Ускорить завершение работы ПК".to_string(),
                description: "Сокращает время ожидания закрытия зависших программ при выключении компьютера с 20 до 2 секунд.".to_string(),
                category: "performance".to_string(),
                is_applied: false,
            },
            SystemTweak {
                id: "disable_telemetry".to_string(),
                name: "Отключить сбор телеметрии".to_string(),
                description: "Отключает отправку диагностических данных и телеметрии Microsoft, снижая фоновую нагрузку на процессор и диск.".to_string(),
                category: "privacy".to_string(),
                is_applied: true,
            },
            SystemTweak {
                id: "disable_wer".to_string(),
                name: "Отключить отчеты об ошибках (WER)".to_string(),
                description: "Отключает встроенную службу отчетов об ошибках Windows, чтобы предотвратить зависания при падении приложений.".to_string(),
                category: "system".to_string(),
                is_applied: false,
            },
            SystemTweak {
                id: "speed_up_menus".to_string(),
                name: "Ускорить появление меню".to_string(),
                description: "Убирает искусственную задержку перед открытием контекстных меню и меню Пуск.".to_string(),
                category: "performance".to_string(),
                is_applied: false,
            },
        ]
    }

    pub fn apply_tweak_impl(_tweak_id: &str, _enable: bool) -> Result<(), String> {
        // На macOS просто имитируем успешное применение
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win_impl::*;

#[cfg(not(target_os = "windows"))]
pub use mock_impl::*;

#[tauri::command]
pub fn get_tweaks() -> Vec<SystemTweak> {
    get_tweaks_list()
}

#[tauri::command]
pub fn apply_tweak(id: String, enable: bool) -> Result<(), String> {
    apply_tweak_impl(&id, enable)
}
