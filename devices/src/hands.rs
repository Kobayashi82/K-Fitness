//! Si alguien está usando el ratón o el teclado de verdad, y no por control remoto.
//!
//! Moonlight y K-Desktop mueven el ratón con entrada simulada (`SendInput`): Windows la entrega sin aparato de origen. La
//! de un ratón o un teclado enchufado lleva el suyo. No se mira qué tecla es ni se guarda nada: solo el momento.

use std::{
    collections::BTreeSet,
    sync::{
        Mutex,
        atomic::{AtomicI64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::{GetRawInputData, HRAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_HEADER, RIDEV_INPUTSINK, RegisterRawInputDevices},
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, RegisterClassW, SetTimer, WM_INPUT, WM_TIMER, WNDCLASSW,
        },
    },
};

/// Minutos distintos con uso, dentro de los últimos `SPAN`, para dar por hecho que hay alguien. Un golpe en la mesa no basta.
const MINUTES: usize = 5;
const SPAN: i64 = 10;

/// Los últimos minutos en que se ha tocado algo.
#[derive(Debug, Default)]
struct Minutes(BTreeSet<i64>);

impl Minutes {
    fn touch(&mut self, minute: i64) {
        self.0.insert(minute);
        self.0.retain(|m| (minute - SPAN + 1..=minute).contains(m));
    }

    fn enough(&self, minute: i64) -> bool {
        self.0.range(minute - SPAN + 1..=minute).count() >= MINUTES
    }
}

static USED: Mutex<Minutes> = Mutex::new(Minutes(BTreeSet::new()));
static REAL: AtomicI64 = AtomicI64::new(0);
static REMOTE: AtomicI64 = AtomicI64::new(0);

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// ¿Hay alguien usando el ratón o el teclado del PC, con las manos, desde hace unos minutos?
pub fn here() -> bool {
    USED.lock().unwrap().enough(now() / 60)
}

/// Cuándo se ha tocado por última vez el ratón o el teclado de verdad, y cuándo por control remoto (0: nunca).
pub fn last() -> (i64, i64) {
    (REAL.load(Ordering::Relaxed), REMOTE.load(Ordering::Relaxed))
}

fn register(window: HWND) -> bool {
    // Ratón (2) y teclado (6) de la página de escritorio, también sin estar delante.
    let devices = [2u16, 6].map(|usage| RAWINPUTDEVICE { usUsagePage: 1, usUsage: usage, dwFlags: RIDEV_INPUTSINK, hwndTarget: window });
    // SAFETY: se pasan dos aparatos válidos con su tamaño.
    unsafe { RegisterRawInputDevices(devices.as_ptr(), 2, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
}

unsafe extern "system" fn on_message(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_INPUT => {
            // SAFETY: todo ceros es una cabecera válida.
            let mut head: RAWINPUTHEADER = unsafe { std::mem::zeroed() };
            let mut size = size_of::<RAWINPUTHEADER>() as u32;
            // SAFETY: `l` es el dato que trae WM_INPUT, y `head` tiene sitio para la cabecera.
            let got = unsafe { GetRawInputData(l as HRAWINPUT, RID_HEADER, (&raw mut head).cast(), &mut size, size_of::<RAWINPUTHEADER>() as u32) };
            if got != u32::MAX {
                let t = now();
                if head.hDevice.is_null() {
                    REMOTE.store(t, Ordering::Relaxed);
                } else if REAL.swap(t, Ordering::Relaxed) / 60 != t / 60 {
                    // Un ratón da cientos de avisos por segundo: basta uno por minuto.
                    USED.lock().unwrap().touch(t / 60);
                }
            }
        }
        // La ventana principal del programa pide lo mismo y se queda con los avisos: se vuelve a pedir de vez en cuando.
        WM_TIMER => {
            register(window);
        }
        _ => {}
    }
    // SAFETY: se pasa tal cual lo que ha llegado.
    unsafe { DefWindowProcW(window, msg, w, l) }
}

/// Se pone a mirar, en su propio hilo y con una ventana que no se ve.
pub fn watch() {
    std::thread::spawn(|| {
        let class: Vec<u16> = "KFitnessManos\0".encode_utf16().collect();
        // SAFETY: la clase y la ventana son de este hilo, que atiende sus mensajes hasta que acaba el programa.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let c = WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&c);
            let window = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), module, std::ptr::null());
            if window.is_null() || !register(window) {
                crate::log("no se puede saber si se usa el ratón de verdad");
                return;
            }
            SetTimer(window, 1, 20_000, None);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_knock_is_not_someone() {
        let mut m = Minutes::default();
        for t in [100, 100, 101, 102, 103] {
            m.touch(t);
        }
        assert!(!m.enough(103));
        m.touch(106);
        assert!(m.enough(106), "cinco minutos distintos en diez");
        assert!(!m.enough(112), "ya hace rato");
        let mut sparse = Minutes::default();
        (0..10).for_each(|k| sparse.touch(100 + k * 4));
        assert!(!sparse.enough(136), "un toque de vez en cuando no es usarlo");
    }
}
