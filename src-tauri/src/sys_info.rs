use serde::Serialize;
use sysinfo::{System, Disks};

#[derive(Serialize, Clone)]
pub struct SystemStats {
    pub os_name: String,
    pub os_version: String,
    pub cpu_name: String,
    pub cpu_usage: f32,
    pub ram_total_mb: u64,
    pub ram_used_mb: u64,
    pub ram_usage_percent: f32,
    pub disk_total_gb: u64,
    pub disk_free_gb: u64,
    pub disk_usage_percent: f32,
}

#[tauri::command]
pub fn get_system_stats() -> SystemStats {
    let mut sys = System::new_all();
    sys.refresh_all();

    // Пауза небольшая, чтобы получить актуальные данные о CPU,
    // но в асинхронном/периодическом режиме это делается иначе.
    // Для простоты мы можем сделать быструю выборку или просто вернуть текущее значение.
    std::thread::sleep(std::time::Duration::from_millis(50));
    sys.refresh_cpu();

    let os_name = System::name().unwrap_or_else(|| "Unknown OS".to_string());
    let os_version = System::os_version().unwrap_or_else(|| "".to_string());
    
    let cpu_name = sys.cpus().first()
        .map(|cpu| cpu.brand().trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());
    
    let cpu_usage = sys.global_cpu_info().cpu_usage();

    let ram_total = sys.total_memory();
    let ram_used = sys.used_memory();
    
    // Переводим в МБ
    let ram_total_mb = ram_total / 1024 / 1024;
    let ram_used_mb = ram_used / 1024 / 1024;
    let ram_usage_percent = if ram_total > 0 {
        (ram_used as f32 / ram_total as f32) * 100.0
    } else {
        0.0
    };

    // Диски (берем основной системный диск C: на Windows или / на macOS)
    let mut disk_total_gb = 0;
    let mut disk_free_gb = 0;
    let mut disk_usage_percent = 0.0;

    let disks = Disks::new_with_refreshed_list();
    for disk in &disks {
        let is_system_disk = if cfg!(target_os = "windows") {
            disk.mount_point().to_str().map_or(false, |path| path.starts_with("C:"))
        } else {
            disk.mount_point().to_str().map_or(false, |path| path == "/")
        };

        if is_system_disk {
            let total = disk.total_space();
            let available = disk.available_space();
            let used = total.saturating_sub(available);
            
            disk_total_gb = total / 1024 / 1024 / 1024;
            disk_free_gb = available / 1024 / 1024 / 1024;
            disk_usage_percent = if total > 0 {
                (used as f32 / total as f32) * 100.0
            } else {
                0.0
            };
            break;
        }
    }

    // Если диск не найден, возьмем просто первый из списка
    if disk_total_gb == 0 {
        if let Some(disk) = disks.first() {
            let total = disk.total_space();
            let available = disk.available_space();
            let used = total.saturating_sub(available);
            
            disk_total_gb = total / 1024 / 1024 / 1024;
            disk_free_gb = available / 1024 / 1024 / 1024;
            disk_usage_percent = if total > 0 {
                (used as f32 / total as f32) * 100.0
            } else {
                0.0
            };
        }
    }

    SystemStats {
        os_name,
        os_version,
        cpu_name,
        cpu_usage,
        ram_total_mb,
        ram_used_mb,
        ram_usage_percent,
        disk_total_gb,
        disk_free_gb,
        disk_usage_percent,
    }
}
