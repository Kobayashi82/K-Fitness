//! Lo que se ve del equipo: si hay alguien delante y si está con algo a pantalla completa.

use windows_sys::Win32::System::SystemInformation::GetTickCount;
use std::sync::OnceLock;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, INPUT, INPUT_0, INPUT_MOUSE, LASTINPUTINFO, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};
use windows_sys::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};

static START: OnceLock<u32> = OnceLock::new();

/// Se llama al arrancar: lo que se toque después es que hay alguien.
pub fn mark_start() {
    // SAFETY: no tiene condiciones.
    START.get_or_init(|| unsafe { GetTickCount() });
}

/// ¿Se ha encendido Windows hace menos de 15 minutos?
pub fn just_booted() -> bool {
    // SAFETY: no tiene condiciones.
    let up = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
    up < 15 * 60 * 1000
}

/// ¿Se ha tocado algo desde que arrancó el programa? Recién encendido, Windows da por «tocado» el propio arranque.
pub fn used_since_start() -> bool {
    let Some(start) = START.get() else { return false };
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` es válida y lleva su tamaño.
    let ok = unsafe { GetLastInputInfo(&mut info) } != 0;
    ok && (info.dwTime.wrapping_sub(start.wrapping_add(3000)) as i32) > 0
}

/// Mueve el ratón un punto para que se encienda la pantalla.
pub fn wake_screen() {
    let step = |dx| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } };
    let moves = [step(1), step(-1)];
    // SAFETY: se pasan dos eventos válidos con su tamaño.
    unsafe { SendInput(2, moves.as_ptr(), size_of::<INPUT>() as i32) };
}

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
