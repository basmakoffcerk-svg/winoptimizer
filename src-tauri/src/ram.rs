#[cfg(target_os = "windows")]
use sysinfo::System;

// Windows-реализация
#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use std::ffi::c_void;

    type HANDLE = *mut c_void;
    type BOOL = i32;
    type DWORD = u32;

    #[link(name = "psapi")]
    extern "system" {
        fn EmptyWorkingSet(hProcess: HANDLE) -> BOOL;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
        fn CloseHandle(hObject: HANDLE) -> BOOL;
    }

    const PROCESS_QUERY_INFORMATION: DWORD = 0x0400;
    const PROCESS_SET_QUOTA: DWORD = 0x0100;

    pub fn boost_ram_impl() -> Result<u64, String> {
        let mut sys = System::new_all();
        sys.refresh_memory();
        let before_mem = sys.used_memory();

        sys.refresh_processes();
        
        for (&pid, _) in sys.processes() {
            let pid_val = pid.as_u32();
            unsafe {
                // Открываем процесс с правами на изменение квоты памяти и получение информации
                let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid_val);
                if !handle.is_null() {
                    // Вызываем EmptyWorkingSet, сбрасывающий рабочий набор памяти процесса в файл подкачки
                    let _ = EmptyWorkingSet(handle);
                    CloseHandle(handle);
                }
            }
        }

        // Замеряем повторно
        sys.refresh_memory();
        let after_mem = sys.used_memory();

        // Считаем разницу (в байтах)
        let freed_bytes = before_mem.saturating_sub(after_mem);
        Ok(freed_bytes)
    }
}

// macOS-реализация (Mock-данные)
#[cfg(not(target_os = "windows"))]
mod mock_impl {
    pub fn boost_ram_impl() -> Result<u64, String> {
        // Имитируем успешный сброс памяти
        std::thread::sleep(std::time::Duration::from_millis(800));
        // Возвращаем фейковый размер освобожденной памяти (~1.12 ГБ)
        Ok(1202840912)
    }
}

#[cfg(target_os = "windows")]
pub use win_impl::*;

#[cfg(not(target_os = "windows"))]
pub use mock_impl::*;

#[tauri::command]
pub fn boost_ram() -> Result<u64, String> {
    boost_ram_impl()
}
