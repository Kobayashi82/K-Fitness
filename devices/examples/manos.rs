//! Dice en directo si lo que mueve el ratón o el teclado es de verdad o de control remoto.
//! `manos`: hasta cerrarlo, apuntándolo también en manos.txt de la carpeta temporal. `manos --simular`: mueve el ratón con
//! entrada simulada y comprueba que se toma por remota.

use std::{io::Write, time::Duration};

use kfitness_devices::hands;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput};

fn main() {
    hands::watch();
    std::thread::sleep(Duration::from_millis(500));
    if std::env::args().any(|a| a == "--simular") {
        let before = hands::last();
        for dx in [1, -1, 1, -1] {
            let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } };
            // SAFETY: un evento válido con su tamaño.
            unsafe { SendInput(1, &i, size_of::<INPUT>() as i32) };
        }
        std::thread::sleep(Duration::from_millis(500));
        println!("antes (real, remoto) {before:?}, después {:?}", hands::last());
        return;
    }
    let path = std::env::temp_dir().join("manos.txt");
    let mut log = std::fs::File::create(&path).expect("no se puede escribir el registro");
    println!("Mueve el ratón o escribe. Se apunta en {}\n", path.display());
    let mut seen = hands::last();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let (real, remote) = hands::last();
        let what = match (real != seen.0, remote != seen.1) {
            (true, true) => "DE VERDAD y REMOTO a la vez",
            (true, false) => "DE VERDAD (ratón o teclado del PC)",
            (false, true) => "REMOTO (simulado)",
            _ => continue,
        };
        seen = (real, remote);
        let line = format!("{}  {what}", real.max(remote));
        println!("{line}");
        let _ = writeln!(log, "{line}");
    }
}
