//! Lo que se ve del equipo: si hay alguien delante y si está con algo a pantalla completa.

use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};

/// Segundos sin tocar teclado ni ratón.
fn idle() -> i64 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` es válida y lleva su tamaño.
    unsafe {
        if GetLastInputInfo(&mut info) == 0 {
            return 0;
        }
        (GetTickCount().wrapping_sub(info.dwTime) / 1000) as i64
    }
}

/// (segundos sin tocar nada, juego o vídeo a pantalla completa). Con la sesión bloqueada no hay nadie.
pub fn seen() -> (i64, bool) {
    let mut state = 0;
    // SAFETY: `state` es un entero válido donde escribir.
    let ok = unsafe { SHQueryUserNotificationState(&mut state) } >= 0;
    if ok && state == QUNS_NOT_PRESENT {
        return (i64::MAX / 4, false);
    }
    (idle(), ok && [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&state))
}
