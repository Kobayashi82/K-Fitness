//! Tramas de la báscula (protocolo QN/Yolanda, ver `docs/PROTOCOLO.md`).

use std::time::{SystemTime, UNIX_EPOCH};

/// Época de las básculas QN: segundos Unix − esto.
pub const QN_EPOCH: i64 = 946_702_800;

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// `0x12`: información de la báscula. Se repite hasta que se configura.
    Info { protocol: u8 },
    /// `0x14`: pide la hora.
    TimeRequest,
    /// `0x21`: pide el saludo (y entonces se le piden las pesadas guardadas).
    Handshake,
    /// `0x10`: medida en directo.
    Live(Live),
    /// `0x23`: pesada guardada (hecha sin conexión).
    Stored(Stored),
    Other(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveState {
    Measuring,
    Stable,
    Impedance,
    Unknown(u8),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Live {
    pub weight_kg: f64,
    pub state: LiveState,
    pub r50: i32,
    pub r500: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stored {
    pub total: u8,
    pub index: u8,
    /// Hora según el reloj de la báscula (segundos Unix).
    pub timestamp: i64,
    pub weight_kg: f64,
    pub r50: i32,
    pub r500: i32,
}

pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |a, b| a.wrapping_add(*b))
}

fn with_checksum(mut frame: Vec<u8>) -> Vec<u8> {
    frame.push(checksum(&frame));
    frame
}

fn be16(b: &[u8], i: usize) -> i32 {
    ((b[i] as i32) << 8) | b[i + 1] as i32
}

/// Decodifica una trama. `None` si es corta o el checksum no cuadra.
pub fn parse(b: &[u8]) -> Option<Frame> {
    if b.len() < 3 || checksum(&b[..b.len() - 1]) != b[b.len() - 1] {
        return None;
    }
    Some(match b[0] {
        0x12 => Frame::Info { protocol: b[2] },
        0x14 => Frame::TimeRequest,
        0x21 => Frame::Handshake,
        0x10 if b.len() >= 11 => Frame::Live(Live {
            weight_kg: be16(b, 3) as f64 / 100.0,
            state: match b[5] {
                0x00 => LiveState::Measuring,
                0x01 => LiveState::Stable,
                0x11 => LiveState::Impedance,
                x => LiveState::Unknown(x),
            },
            r50: be16(b, 6),
            r500: be16(b, 8),
        }),
        0x23 if b.len() >= 16 => Frame::Stored(Stored {
            total: b[3],
            index: b[4],
            timestamp: u32::from_le_bytes([b[5], b[6], b[7], b[8]]) as i64 + QN_EPOCH,
            weight_kg: be16(b, 9) as f64 / 100.0,
            r50: be16(b, 11),
            r500: be16(b, 13),
        }),
        op => Frame::Other(op),
    })
}

fn qn_now() -> [u8; 4] {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    ((now - QN_EPOCH) as u32).to_le_bytes()
}

/// Configuración: unidad kg.
pub fn cmd_config(protocol: u8) -> Vec<u8> {
    with_checksum(vec![0x13, 0x09, protocol, 0x01, 0x10, 0, 0, 0, 0])
}

/// Hora, nada más configurar (sin checksum).
pub fn cmd_time() -> Vec<u8> {
    let t = qn_now();
    vec![0x02, t[0], t[1], t[2], t[3]]
}

/// Respuesta a `0x14`.
pub fn cmd_time_reply(protocol: u8) -> Vec<u8> {
    let t = qn_now();
    with_checksum(vec![0x20, 0x08, protocol, t[0], t[1], t[2], t[3]])
}

/// Respuesta a `0x21`: dos tramas de saludo y la petición de pesadas guardadas.
pub fn cmd_handshake(protocol: u8) -> [Vec<u8>; 3] {
    [
        with_checksum(vec![0xA0, 0x0D, 0x04, 0xFE, 0, 0, 0, 0, 0, 0, 0, 0]),
        with_checksum(vec![0xA0, 0x0D, 0x02, 0x01, 0x00, 0x08, 0x00, 0x21, 0x06, 0xB8, 0x04, 0x02]),
        with_checksum(vec![0x22, 0x06, protocol, 0x00, 0x03]),
    ]
}

/// Confirmación de medida terminada (variante 0xFF).
pub fn cmd_ack(protocol: u8) -> Vec<u8> {
    with_checksum(vec![0x1F, 0x05, protocol, 0x10])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|x| u8::from_str_radix(x, 16).unwrap()).collect()
    }

    // Tramas reales capturadas el 1-12-2026
    #[test]
    fn info() {
        assert_eq!(parse(&hex("12 13 FF FB 01 00 16 28 9A 01 03 18 01 02 07 00 00 1C 3A")), Some(Frame::Info { protocol: 0xFF }));
    }

    #[test]
    fn live_with_impedance() {
        let f = parse(&hex("10 0C FF 19 78 01 02 2D 01 FC 00 D9")).unwrap();
        assert_eq!(f, Frame::Live(Live { weight_kg: 65.2, state: LiveState::Stable, r50: 557, r500: 508 }));
    }

    #[test]
    fn live_states() {
        let Some(Frame::Live(l)) = parse(&hex("10 0C FF 19 78 11 00 00 00 00 00 BD")) else { panic!() };
        assert_eq!(l.state, LiveState::Impedance);
        let Some(Frame::Live(l)) = parse(&hex("10 0C FF 19 28 00 00 00 00 00 00 5C")) else { panic!() };
        assert_eq!((l.weight_kg, l.state), (64.4, LiveState::Measuring));
    }

    #[test]
    fn stored() {
        let f = parse(&hex("23 14 FF 02 02 0F BC A1 32 19 64 02 1C 01 EC 00 00 00 00 60")).unwrap();
        let Frame::Stored(s) = f else { panic!() };
        assert_eq!((s.total, s.index, s.weight_kg, s.r50, s.r500), (2, 2, 65.0, 540, 492));
        // 2026-12-01 23:10:39 hora peninsular (22:10:39 UTC)
        assert_eq!(s.timestamp, 1_796_163_039);
    }

    #[test]
    fn bad_checksum() {
        assert_eq!(parse(&hex("10 0C FF 19 78 01 02 2D 01 FC 00 D8")), None);
    }

    #[test]
    fn commands() {
        assert_eq!(cmd_config(0xFF), hex("13 09 FF 01 10 00 00 00 00 2C"));
        assert_eq!(cmd_handshake(0xFF)[0], hex("A0 0D 04 FE 00 00 00 00 00 00 00 00 AF"));
        assert_eq!(cmd_handshake(0xFF)[1], hex("A0 0D 02 01 00 08 00 21 06 B8 04 02 9D"));
        assert_eq!(cmd_handshake(0xFF)[2], hex("22 06 FF 00 03 2A"));
    }
}
