use serde::Serialize;
use windows::core::Interface;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::ProcessStatus::GetModuleBaseNameW;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};

use crate::features::icon_util::get_icon_base64_by_pid;

#[derive(Serialize, Clone)]
pub struct AudioAppInfo {
    pub pid: u32,
    pub name: String,
    pub volume: f32,
    pub icon: Option<String>,
}

// Fungsi bantu untuk mendapatkan nama aplikasi dari PID
fn get_process_name(pid: u32) -> String {
    unsafe {
        let handle = match OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) {
            Ok(h) => h,
            Err(_) => return format!("PID: {}", pid),
        };

        let mut name_buf = [0u16; 260];
        let len = GetModuleBaseNameW(handle, None, &mut name_buf);
        let _ = CloseHandle(handle);

        if len > 0 {
            let name = String::from_utf16_lossy(&name_buf[..len as usize]);
            // Hilangkan ekstensi .exe agar lebih rapi (opsional)
            return name.strip_suffix(".exe").unwrap_or(&name).to_string();
        }
    }
    format!("Process {}", pid)
}

pub fn get_audio_sessions_data() -> Result<Vec<AudioAppInfo>, Box<dyn std::error::Error>> {
    let mut app_list = Vec::new();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;

        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        let count = sessions.GetCount()?;

        for i in 0..count {
            let session_control = sessions.GetSession(i)?;

            let session_control_2: IAudioSessionControl2 = match session_control.cast() {
                Ok(sc) => sc,
                Err(_) => continue,
            };

            let pid = match session_control_2.GetProcessId() {
                Ok(p) => p,
                Err(_) => continue,
            };

            if pid == 0 {
                continue;
            }

            let simple_volume: ISimpleAudioVolume = match session_control.cast() {
                Ok(sv) => sv,
                Err(_) => continue,
            };

            let volume = simple_volume.GetMasterVolume().unwrap_or(0.0);
            let name = get_process_name(pid);
            let icon = get_icon_base64_by_pid(pid).ok();

            app_list.push(AudioAppInfo {
                pid,
                name,
                volume,
                icon,
            });
        }

        CoUninitialize();
    }

    Ok(app_list)
}

pub fn set_app_volume_by_pid(
    target_pid: u32,
    new_volume: f32,
) -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;

        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        let count = sessions.GetCount()?;

        for i in 0..count {
            let session_control = sessions.GetSession(i)?;
            let session_control_2: IAudioSessionControl2 = match session_control.cast() {
                Ok(sc) => sc,
                Err(_) => continue,
            };

            if let Ok(pid) = session_control_2.GetProcessId() {
                if pid == target_pid {
                    let simple_volume: ISimpleAudioVolume = session_control.cast()?;
                    let _ = simple_volume.SetMasterVolume(new_volume, std::ptr::null_mut());
                    break;
                }
            }
        }

        CoUninitialize();
    }
    Ok(())
}
