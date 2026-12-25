//! lumiStudio: 새 파일 (2026-11-25) — `PlatformDisplay::monitor_key`의 Windows 구현(창 위치에 모니터 기억).
//!
//! `WindowsDisplay::uuid`는 GDI 출력 이름(`\\.\DISPLAY1`)의 해시라, 같은 단자에 다른 모니터를 꽂아도 같고
//! `DisplayId`(HMONITOR)는 연결이 바뀔 때마다 달라진다. 여기서는 그 출력에 붙은 **모니터 장치**의
//! 인터페이스 경로(`\\?\DISPLAY#DEL40F4#5&2b5b0e3b&0&UID4352#{e6f07b5f-…}`)를 돌려준다.
//! 제조사·제품 코드(EDID)와 PnP 인스턴스(연결 자리)가 들어 있어 재부팅 뒤에도 같고,
//! 같은 단자에 다른 모니터를 꽂으면 달라진다(같은 모델 두 대도 인스턴스가 다르다).
//! 복제(미러) 화면이면 첫 번째 활성 모니터를 쓴다.

use windows::{
    Win32::{
        Graphics::Gdi::{DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICEW, EnumDisplayDevicesW},
        UI::WindowsAndMessaging::EDD_GET_DEVICE_INTERFACE_NAME,
    },
    core::PCWSTR,
};

/// `device_name`은 `GetMonitorInfoW`의 `szDevice`(NUL 로 끝남).
pub(crate) fn monitor_key(device_name: &[u16; 32]) -> Option<String> {
    for index in 0..8u32 {
        let mut device = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: `device_name`은 NUL 로 끝나는 장치 이름이고 `device.cb`를 채웠다.
        let found = unsafe {
            EnumDisplayDevicesW(
                PCWSTR(device_name.as_ptr()),
                index,
                &mut device,
                EDD_GET_DEVICE_INTERFACE_NAME,
            )
        };
        if !found.as_bool() {
            break;
        }
        if device.StateFlags.0 & DISPLAY_DEVICE_ACTIVE.0 == 0 {
            continue;
        }
        let len = device
            .DeviceID
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(device.DeviceID.len());
        let id = String::from_utf16_lossy(&device.DeviceID[..len]);
        if !id.trim().is_empty() {
            return Some(id);
        }
    }
    None
}
