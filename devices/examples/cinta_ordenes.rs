//! Prueba de órdenes de la cinta (los datos por FTMS; las órdenes por FitShow, que por FTMS las rechaza): arrancar, velocidades hasta la máxima, inclinación máxima y parar.
//! LA CINTA SE MUEVE: sin nadie encima, sin nada alrededor y con la llave de seguridad a mano.
//! `cargo run -p kfitness-devices --example cinta_ordenes -- mover` 
//! Con `cuenta` (LA CINTA SE MUEVE, a 1 km/h) prueba varias formas de arrancarla, para ver si alguna se salta la cuenta atrás.
//! Con `llevar` hace un paseo suave con alguien encima, que la arranca con su botón; si toca algo, se suelta el mando.
//! Sin nada no manda órdenes: espera hasta 10 minutos a que alguien ande y escucha hasta que pare.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use btleplug::api::{Central, Characteristic, Manager as _, Peripheral as _, ScanFilter, ValueNotification, WriteType};
use btleplug::platform::{Manager, Peripheral};
use futures::{Stream, StreamExt};
use uuid::Uuid;

const DATOS: Uuid = Uuid::from_u128(0x00002acd_0000_1000_8000_00805f9b34fb);
const ESTADO: Uuid = Uuid::from_u128(0x00002ada_0000_1000_8000_00805f9b34fb);
/// FitShow: respuestas y órdenes. Tramas `02 … xor 03`.
const RESPUESTAS: Uuid = Uuid::from_u128(0x0000fff1_0000_1000_8000_00805f9b34fb);
const ORDENES: Uuid = Uuid::from_u128(0x0000fff2_0000_1000_8000_00805f9b34fb);
const PARAR: [u8; 2] = [0x53, 0x03];
/// Canal propio de MERACH: hay que saludar antes de dar órdenes. Secuencia sacada de qdomyos-zwift.
const SALUDO: Uuid = Uuid::from_u128(0x59554c55_0000_6666_8888_4d4552414348);

struct Cinta<S> {
    p: Peripheral,
    ordenes: Characteristic,
    datos: S,
    inicio: Instant,
    velocidad: f64,
    cuesta: f64,
    /// Por encima de esto (km/h), algo va mal y se para.
    tope: f64,
    /// Ya en marcha: si se queda a cero, la ha parado alguien y no se sigue.
    andando: bool,
    /// Última vez que se movía. A veces manda un cero suelto estando en marcha.
    movida: Instant,
    /// Último estado FitShow, para enseñarlo solo cuando cambia.
    fase: u8,
    /// En `llevar`: velocidad e inclinación pedidas. Si la cinta dice otra cosa, la ha tocado quien anda.
    pedido: Option<(f64, f64)>,
}

fn trama(carga: &[u8]) -> Vec<u8> {
    let mut t = vec![0x02];
    t.extend(carga);
    t.push(carga.iter().fold(0, |x, b| x ^ b));
    t.push(0x03);
    t
}

impl<S: Stream<Item = ValueNotification> + Unpin> Cinta<S> {
    /// Enseña lo que llega y devuelve la respuesta a una orden, si lo es.
    fn leer(&mut self, n: &ValueNotification) -> Result<Option<Vec<u8>>> {
        let (t, v) = (self.inicio.elapsed().as_secs_f32(), &n.value);
        if n.uuid == DATOS && v.len() >= 4 {
            self.velocidad = u16::from_le_bytes([v[2], v[3]]) as f64 / 100.0;
            if v.starts_with(&[0x8c, 0x05]) && v.len() == 19 {
                let metros = u32::from_le_bytes([v[4], v[5], v[6], 0]);
                self.cuesta = i16::from_le_bytes([v[7], v[8]]) as f64 / 10.0;
                let segundos = u16::from_le_bytes([v[17], v[18]]);
                println!("{t:5.1}  {:.1} km/h  {:.1} %  {metros} m  {segundos} s  {v:02x?}", self.velocidad, self.cuesta);
            } else {
                println!("{t:5.1}  {v:02x?}");
            }
            if self.velocidad > self.tope {
                bail!("va a {} km/h, más de lo pedido", self.velocidad);
            }
            if self.velocidad > 0.0 {
                self.movida = Instant::now();
            }
            if self.andando && self.movida.elapsed().as_secs() >= 3 {
                bail!("se ha parado desde la cinta");
            }
        } else if n.uuid == ESTADO {
            println!("{t:5.1}  estado {v:02x?}");
            if self.andando && matches!(v.first(), Some(0x02 | 0x03)) {
                bail!("parada desde la cinta o con la llave");
            }
        } else if n.uuid == SALUDO {
            println!("{t:5.1}  saludo {v:02x?}");
        } else if n.uuid == RESPUESTAS && v.len() >= 4 {
            if v[1] != 0x51 {
                return Ok(Some(v.clone()));
            }
            if v[2] != self.fase || v[2] == 3 {
                self.fase = v[2];
                println!("{t:5.1}  fase {} {v:02x?}", v[2]);
            }
            if matches!(v[2], 5 | 6) {
                bail!("error o llave de seguridad quitada (fase {})", v[2]);
            }
        }
        Ok(None)
    }

    async fn escuchar(&mut self, segundos: u64) -> Result<()> {
        let fin = tokio::time::Instant::now() + Duration::from_secs(segundos);
        while let Ok(n) = tokio::time::timeout_at(fin, self.datos.next()).await {
            self.leer(&n.context("se ha cortado la conexión")?)?;
        }
        Ok(())
    }

    async fn orden(&mut self, nombre: &str, bytes: &[u8]) -> Result<()> {
        println!("--> {nombre}  {bytes:02x?}");
        self.p.write(&self.ordenes, &trama(bytes), WriteType::WithResponse).await?;
        let fin = tokio::time::Instant::now() + Duration::from_secs(3);
        while let Ok(n) = tokio::time::timeout_at(fin, self.datos.next()).await {
            if let Some(r) = self.leer(&n.context("se ha cortado la conexión")?)? {
                println!("<-- {r:02x?}");
                if r[1..3] == bytes[..2] {
                    return Ok(());
                }
            }
        }
        bail!("{nombre}: sin respuesta")
    }

    async fn a_velocidad(&mut self, kmh: f64) -> Result<()> {
        self.tope = self.velocidad.max(kmh) + 0.6;
        let v = (kmh * 10.0).round() as u8;
        self.orden(&format!("{kmh} km/h"), &[0x53, 0x02, v, self.cuesta as u8]).await?;
        let antes = Instant::now();
        while (self.velocidad - kmh).abs() > 0.05 {
            if antes.elapsed().as_secs() > 40 {
                bail!("no llega a {kmh} km/h: se queda en {}", self.velocidad);
            }
            self.escuchar(1).await?;
        }
        println!("    {kmh} km/h en {:.0} s", antes.elapsed().as_secs_f32());
        self.escuchar(5).await
    }

    async fn a_cuesta(&mut self, pct: f64) -> Result<()> {
        let v = (self.velocidad * 10.0).round() as u8;
        self.orden(&format!("inclinación {pct} %"), &[0x53, 0x02, v, pct as u8]).await?;
        let antes = Instant::now();
        while (self.cuesta - pct).abs() > 0.05 {
            if antes.elapsed().as_secs() > 90 {
                bail!("no llega al {pct} %: se queda en {}", self.cuesta);
            }
            self.escuchar(1).await?;
        }
        println!("    {pct} % en {:.0} s", antes.elapsed().as_secs_f32());
        // El dato puede ir por delante del motor.
        self.escuchar(20).await
    }

    async fn arrancar(&mut self) -> Result<()> {
        self.tope = 2.0;
        self.orden("preparar", &[0x53, 0x09]).await.unwrap_or_else(|e| println!("{e}"));
        self.orden("arrancar", &[0x53, 0x01, 0, 0, 0, 0, 0, 0, 0, 0]).await?;
        // Hace una cuenta atrás antes de moverse.
        for _ in 0..15 {
            self.escuchar(1).await?;
            if self.velocidad > 0.0 {
                self.andando = true;
                return self.escuchar(4).await;
            }
        }
        bail!("no ha arrancado")
    }

    /// Arranca y para de varias formas, contando lo que tarda en moverse.
    async fn cuenta(&mut self) -> Result<()> {
        self.saludar().await?;
        let empezar: &[u8] = &[0x53, 0x01, 0, 0, 0, 0, 0, 0, 0, 0];
        let formas: [(&str, &[&[u8]]); 4] = [
            ("preparar y arrancar", &[&[0x53, 0x09], empezar]),
            ("solo arrancar", &[empezar]),
            ("solo preparar", &[&[0x53, 0x09]]),
            ("solo velocidad", &[&[0x53, 0x02, 10, 0]]),
        ];
        for (nombre, tramas) in formas {
            println!("=== {nombre}");
            (self.tope, self.andando) = (2.0, false);
            let antes = Instant::now();
            for t in tramas {
                println!("--> {t:02x?}");
                self.p.write(&self.ordenes, &trama(t), WriteType::WithResponse).await?;
                self.escuchar(0).await?;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            while self.velocidad == 0.0 && antes.elapsed().as_secs() < 10 {
                self.escuchar(1).await?;
            }
            if self.velocidad > 0.0 {
                println!("=== {nombre}: se mueve a los {:.0} s", antes.elapsed().as_secs_f32());
                self.escuchar(3).await?;
            } else {
                println!("=== {nombre}: no arranca");
            }
            if !self.parar().await {
                bail!("no confirma la parada");
            }
        }
        Ok(())
    }

    /// Insiste hasta comprobar que está quieta.
    async fn parar(&mut self) -> bool {
        (self.tope, self.andando) = (f64::INFINITY, false);
        for _ in 0..8 {
            let r = self.orden("parar", &PARAR).await;
            let e = self.escuchar(8).await;
            println!("    {r:?} {e:?}");
            if e.is_ok() && self.velocidad == 0.0 {
                return true;
            }
        }
        false
    }

    fn tocada(&self) -> bool {
        self.pedido.is_some_and(|(v, c)| (self.velocidad - v).abs() > 0.05 || (self.cuesta - c).abs() > 0.05)
    }

    /// Deja pasar el tiempo vigilando. `false` si hay que soltar el mando (dos segundos seguidos, por los datos sueltos).
    async fn mantener(&mut self, segundos: u64) -> Result<bool> {
        let mut raro = 0;
        for _ in 0..segundos {
            self.escuchar(1).await?;
            raro = if self.tocada() { raro + 1 } else { 0 };
            if raro >= 2 {
                return Ok(false);
            }
        }
        Ok(raro == 0 || self.mantener_uno().await?)
    }

    async fn mantener_uno(&mut self) -> Result<bool> {
        self.escuchar(2).await?;
        Ok(!self.tocada())
    }

    /// Una orden y esperar a que la cinta la dé por buena. `false` si no lo hace: alguien la ha tocado.
    async fn pedir(&mut self, kmh: f64, pct: f64) -> Result<bool> {
        if kmh > 6.0 || pct > 5.0 || self.tocada() {
            return Ok(false);
        }
        self.tope = self.velocidad.max(kmh) + 0.6;
        self.orden(&format!("{kmh} km/h, {pct} %"), &[0x53, 0x02, (kmh * 10.0).round() as u8, pct as u8]).await?;
        self.pedido = Some((kmh, pct));
        for _ in 0..8 {
            self.escuchar(1).await?;
            if !self.tocada() {
                return self.mantener(2).await;
            }
        }
        Ok(false)
    }

    /// Paseo con alguien encima. `false` si ha tomado el mando.
    async fn paseo(&mut self) -> Result<bool> {
        // (km/h, %, segundos)
        let tramos = [
            (2.0, 0.0, 45), (3.5, 0.0, 45), (5.0, 0.0, 45), (6.0, 0.0, 40), (4.0, 0.0, 20),
            (4.0, 3.0, 45), (3.0, 5.0, 40), (3.0, 0.0, 40), (1.0, 0.0, 8),
        ];
        let (mut v, mut c) = (self.velocidad, self.cuesta);
        for (kmh, pct, segundos) in tramos {
            while v != kmh {
                v = if v < kmh { ((v * 2.0).floor() / 2.0 + 0.5).min(kmh) } else { ((v * 2.0).ceil() / 2.0 - 0.5).max(kmh) };
                if !self.pedir(v, c).await? {
                    return Ok(false);
                }
            }
            if c != pct {
                c = pct;
                if !self.pedir(v, c).await? {
                    return Ok(false);
                }
            }
            println!("==== {kmh} km/h, {pct} % durante {segundos} s");
            if !self.mantener(segundos).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    async fn saludar(&mut self) -> Result<()> {
        let saludo = self.p.characteristics().into_iter().find(|c| c.uuid == SALUDO).context("sin canal de saludo")?;
        self.p.subscribe(&saludo).await?;
        println!("--> saludo");
        self.p.write(&saludo, &[0xaa, 0x01, 0x00, 0x01, 0x55], WriteType::WithResponse).await?;
        self.escuchar(1).await
    }

    async fn prueba(&mut self) -> Result<()> {
        self.saludar().await?;
        for (nombre, dato) in [("modelo", 0), ("límites de velocidad", 2), ("límites de inclinación", 3)] {
            self.orden(nombre, &[0x50, dato]).await.unwrap_or_else(|e| println!("{e}"));
        }
        // Antes de correr, comprobar que sabe parar.
        self.arrancar().await?;
        if !self.parar().await {
            bail!("no hace caso a la orden de parar");
        }
        println!("==== La parada funciona: a por los límites ====");
        self.arrancar().await?;
        for v in [1.0, 3.0, 6.0, 9.0, 12.0, 6.0, 2.0] {
            self.a_velocidad(v).await?;
        }
        for c in [5.0, 15.0, 0.0] {
            self.a_cuesta(c).await?;
        }
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cuenta = std::env::args().any(|a| a == "cuenta");
    let mover = cuenta || std::env::args().any(|a| a == "mover");
    let central = Manager::new().await?.adapters().await?.into_iter().next().context("no hay adaptador Bluetooth")?;
    central.start_scan(ScanFilter::default()).await?;
    let mut hallada = None;
    'buscar: for _ in 0..20 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        for p in central.peripherals().await? {
            if p.properties().await?.and_then(|d| d.local_name).is_some_and(|n| n.starts_with("MRK-T12")) {
                hallada = Some(p);
                break 'buscar;
            }
        }
    }
    central.stop_scan().await?;
    let p = hallada.context("la cinta no aparece")?;
    p.connect().await?;
    p.discover_services().await?;
    let datos = p.notifications().await?;
    let todas = p.characteristics();
    for u in [DATOS, ESTADO, RESPUESTAS] {
        p.subscribe(todas.iter().find(|c| c.uuid == u).context("falta una característica")?).await?;
    }
    let ordenes = todas.iter().find(|c| c.uuid == ORDENES).context("sin órdenes")?.clone();
    let mut c = Cinta { p, ordenes, datos, inicio: Instant::now(), velocidad: 0.0, cuesta: 0.0, tope: 2.0, andando: false, movida: Instant::now(), fase: 0, pedido: None };
    c.escuchar(3).await?;
    if mover {
        if c.velocidad > 0.0 {
            bail!("la cinta ya está en marcha: no la toco");
        }
        let resultado = tokio::select! {
            r = async { if cuenta { c.cuenta().await } else { c.prueba().await } } => r,
            _ = tokio::signal::ctrl_c() => Err(anyhow::anyhow!("cancelada")),
        };
        println!("Prueba: {resultado:?}");
        // Pase lo que pase, parar, y comprobar que se para.
        let parada = c.parar().await;
        println!("{}", if parada { "PARADA" } else { "NO CONFIRMA LA PARADA: usar la llave de seguridad" });
    }
    if !mover {
        c.tope = f64::INFINITY;
        let llevar = std::env::args().any(|a| a == "llevar");
        if llevar {
            if c.velocidad > 0.0 {
                bail!("la cinta ya está en marcha: no la toco");
            }
            c.saludar().await?;
        }
        println!("ESCUCHANDO");
        while llevar && c.velocidad == 0.0 {
            if c.inicio.elapsed().as_secs() > 600 {
                bail!("nadie la ha puesto en marcha");
            }
            c.escuchar(1).await?;
        }
        if llevar {
            c.escuchar(6).await?;
            if c.velocidad > 0.0 && c.velocidad <= 2.0 {
                let r = c.paseo().await;
                println!("Paseo: {r:?}");
                if !matches!(r, Ok(false)) {
                    println!("{}", if c.parar().await { "PARADA" } else { "NO CONFIRMA LA PARADA: usar su botón" });
                }
                c.pedido = None;
                c.tope = f64::INFINITY;
                println!("mando suelto: solo escucho");
            }
        }
        let (mut anduvo, mut quieta) = (llevar, 0);
        while c.inicio.elapsed().as_secs() < if anduvo { 1800 } else { 600 } && quieta < 60 {
            c.escuchar(1).await?;
            anduvo |= c.velocidad > 0.0;
            quieta = if anduvo && c.velocidad == 0.0 { quieta + 1 } else { 0 };
        }
    }
    c.p.disconnect().await?;
    Ok(())
}
