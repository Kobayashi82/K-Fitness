# K-Fitness. Plan del programa

Creado: 2026-12-12 · Reescrito: 2026-12-13 · Estado: en uso. Cada apartado dice lo que está hecho y lo que falta.

## Objetivo

Bajar de peso, hacer más ejercicio y pasar menos horas seguidas sentado delante del PC. Un programa que prepare el plan
de cada persona, avise de cuándo toca moverse, compruebe que se cumple y lleve el historial de todo.

El bloqueo del PC queda aplazado (2026-12-13): por ahora solo avisa.

## Tecnología

**Tauri 2 (Rust y React) con un servidor web dentro.** Un solo programa que arranca con Windows y se queda en la
bandeja. La misma interfaz sirve en la ventana del PC y en el navegador del móvil.

- Una web sola no vale: no puede saber cuánto tiempo llevas sentado, ni registrar la cinta con todo cerrado.
- K-Scale ya está hecho así: se aprovechan el Bluetooth, las fórmulas, los perfiles y las pantallas.
- La alternativa era C# (lo de K-Desktop).

### Organización

```
K-Fitness/
  core/      perfiles, plan, historial, dieta y reglas (sin interfaz)
  devices/   Bluetooth: cinta, báscula y banda de pulso
  vision/    postura y conteo de repeticiones
  server/    web para el móvil y entrada de vídeo
  app/       Tauri: ventanas, bandeja y avisos
  ui/        React, para el PC y el móvil
  android/   app de la cámara, en Kotlin
  docs/      protocolos y notas
```

- Una sola base de datos SQLite, en el PC y fuera del repo. Se importa lo que haya en K-Scale.
- Todo pasa por `core`: la cinta, la cámara y la báscula solo avisan de lo que ha ocurrido, y `core` decide si el día
  está cumplido.

## Piezas

### 1. Perfiles y asistente

- Un solo perfil, más sencillo (2026-12-13): lo usa una persona.
- El asistente pregunta edad, sexo, altura, peso, objetivo, experiencia, lesiones, material, días y tiempo disponibles.
- Preguntas de salud previas. Si alguna respuesta lo aconseja, recomienda consultar a un médico antes de empezar.
- Pruebas físicas iniciales, sin llegar al límite: caminar a ritmo fijo en la cinta, sentadillas, flexiones y plancha.
  Dan el punto de partida y se repiten cada 4 semanas para ajustar el plan y ver el progreso.

### 2. Plan de ejercicio

- Por semanas: qué toca cada día, de qué tipo (fuerza, cardio) y cuándo se descansa.
- Subidas graduales y semanas más suaves. Se ajusta a lo que se va cumpliendo y a lo que ha costado cada sesión.
- Referencia de la OMS para adultos: 150-300 minutos semanales de actividad moderada y fuerza 2 días o más. Se llega
  poco a poco.
- Caminar: meta de 1 hora al día, repartida en ratos (por ejemplo, 3 de 20 minutos, que también cortan las horas sentado).
  Se llega poco a poco, empezando por 20-30 minutos.
- **Hecho** (`core/src/plan.rs`): primero el asistente (salud, molestias, tiempo y tres pruebas cortas); sin él no se propone
  nada. Da un escalón por zona: piernas, brazos, abdomen y espalda. Sube con cada semana cumplida, baja o sube según se
  diga que la sesión fue dura o fácil, y cada cuarta semana es más suave. Los ejercicios parecidos se van alternando.
  Si alguna respuesta de salud lo aconseja, plan muy suave hasta consultarlo. Las pruebas se repiten a las 4 semanas.
- **Hecho:** catálogo de 28 ejercicios animados en su propia página, para hacerlos sueltos, y sesiones a medida.
- **Voz:** Aliya y Sam, de Libra, estilo alegre (`cheerful`) y sin efectos. En Ajustes se elige una, o «Al azar» (una
  distinta o no en cada sesión). Guion en `ui/src/voz-guion.json`, cuándo habla en `ui/src/voz-logica.ts` y grabador en `scripts/voz.py`:
  `python scripts/voz.py grabar Sam --voz sam --estilo cheerful` graba el guion entero (si cambia una frase, borrar antes su WAV y su JSON de `voz-obra`, y repetirlo
  con las dos). Las grabaciones no están en el repo. Falta bajar la música mientras habla.
- Lo deciden reglas fijas, no una IA, para que sea previsible y se pueda comprobar.
- Día de enfermo o de lesión: el plan se adapta y los avisos de ejercicio se paran.
- Catálogo de ejercicios a partir de free-exercise-db (más de 800, con imágenes, licencia Unlicense). Hay que traducir
  los que se usen.
- Cada perfil tiene su lista de material. De momento, sin mancuernas: solo peso corporal, cinta y bicicleta. Al añadir
  material nuevo, se desbloquean sus ejercicios y el plan empieza a usarlos.
- También se pueden crear ejercicios propios.

### 3. Historial

- Peso y composición corporal.
- Sesiones de ejercicios, con sus series y repeticiones.
- Cinta, separando caminar y correr por la velocidad (por ejemplo, correr a partir de unos 7 km/h).
- Bicicleta estática.
- Comidas y calorías.
- Lo que se haga fuera del plan también cuenta.
- **Hecho:** «Historial», con ejercicio (minutos por semana y evolución de cada ejercicio), peso y tensión, y borrar un dato
  equivocado.
- **Hecho:** «Progreso» (`core/src/progress.rs`), todo calculado del historial. Estadísticas por mes, año o siempre: lo más
  hecho, reparto por zonas, récords, calendario, racha, silla y comparación con el periodo anterior si hay datos para ello.
  65 logros con lo que falta para cada uno, y aviso de los nuevos hasta que se cierra. Las rachas van por semanas, con 3
  días activos, para que un descanso no las rompa. No se premia bajar de peso. Los de la silla y las mediciones no se comparten.

### 4. Báscula

- K-Scale pasa a ser parte de K-Fitness y en el futuro se elimina como programa aparte. No se toca hasta que su parte
  funcione aquí.
- Protocolo Bluetooth y fórmulas ya resueltos, comprobados con la app oficial.
- **Hecho:** las 14 medidas de K-Scale, con su rango, el cambio desde la anterior, qué significan y su evolución.

### 5. Cinta: MERACH T12 (plegable, inclinación del 15 %)

- **Comprobado el 14-12-2026:** tiene Bluetooth, se anuncia como `MRK-T12-…` y habla el estándar **FTMS** (servicio 0x1826).
  Se conecta desde el PC sin emparejar. Se mira con `cargo run -p kfitness-devices --example cinta`, que solo lee.
  - **Datos** (0x2ACD, cerca de uno por segundo): `0x058C` con velocidad, distancia (de 10 en 10 m), inclinación, calorías,
    pulso y tiempo; `0x2010` con velocidad y desnivel (en décimas de metro). Al parar lo pone todo a cero: hay que guardar
    el último dato antes.
  - **Pasos: no los envía**, ni por FTMS ni por FitShow; con alguien andando siguen a 0. Habría que estimarlos.
  - **Pulso:** lo da al agarrar los sensores, pero cada vez que los coge empieza en 75 y va cambiando poco a poco. Hasta
    pasado un minuto o más no dice nada fiable, y al soltar los agarres lo pierde. Es un solo número: no distingue una mano de la otra. Falta compararlo con otro aparato.
  - **Órdenes: probadas, funcionan.** Por FTMS las rechaza (código 5); van por **FitShow** (escribir en 0xFFF2, respuesta en
    0xFFF1), tras el saludo de MERACH `aa 01 00 01 55`. Sacado de qdomyos-zwift. Trama: `02 <carga> <xor> 03`.
    Preparar `53 09`, arrancar `53 01` y ocho ceros, velocidad e inclinación juntas `53 02 <km/h × 10> <%>`, parar `53 03`.
    Para arrancar basta `53 09` (o `53 01` sola). La cuenta atrás sale siempre, de cualquier forma: se mueve a los 3-4 s, a
    0,8 km/h (probado el 15-12-2026 con `-- cuenta`).
  - Probado también con alguien encima (`-- llevar`): arranca con su botón, la app sube de 0,5 en 0,5 hasta 6 km/h y 5 %, y
    si se toca algo en la cinta se suelta el mando.
  - Límites comprobados en vacío: de 0,8 a 12 km/h y de 0 a 15 %. Prueba: `--example cinta_ordenes -- mover` (la mueve).
  - La velocidad y la inclinación que envía parecen las pedidas, no las reales: pasa de 0 a 15 % en 3 s. Al mover la
    inclinación hay que contar con que el motor va por detrás.
  - Si se corta el Bluetooth, el PC no puede pararla: las órdenes desde la app necesitan su propio cuidado.
- **Hecho:** la app la lee sola (`devices/src/treadmill.rs`, `core/src/treadmill.rs`, `app/src/belt.rs`). En Hoy y en Ruta sale en
  directo, y al parar el paseo queda en el historial y en la ruta. Detalles:
  - No sabe si hay alguien encima. Lo guarda igual, con «No era yo» y «Corregir». Menos de un minuto no cuenta.
  - No toca el tiempo sentado: de eso se encargarán las cámaras (decisión del usuario).
  - Un corte de Bluetooth de menos de 3 minutos, o cerrar la app un momento, no parte el paseo.
  - Solo admite un programa a la vez: en Ajustes se puede soltar para usar otra aplicación.
- **En pausa** la cinta manda por FTMS lo mismo que parada (todo a cero) y al seguir recupera la cuenta. Por eso la app lee el
  estado por FitShow (0xFFF1, dos por segundo): 0 parada, 2 cuenta atrás, 3 en marcha, 4 frenando, 10 en pausa. Solo lo manda si
  también se escuchan los datos de FTMS (0x2ACD). Para ver si se corta: `--example cinta_app`.
- **Hecho: sesión guiada** (`core/src/guide.rs`, `ui/src/SesionCinta.tsx`). Por tiempo o por distancia, con cinco tipos de sesión que se
  turnan. «Vamos» en la app y arrancar con el botón de la cinta; entonces la app lleva la velocidad y la inclinación.
  - La app nunca la arranca. Si se para, espera, y al arrancar sigue en el mismo punto, a cualquier hora de ese día. Otro día hay que
    pulsar «Seguir».
  - Lo que se cambie con los botones se respeta y vale para el resto de la sesión. También ajusta las siguientes.
  - «Seguir luego» quita la pantalla; al arrancar la cinta vuelve a salir sola.
  - En marcha, las cifras y los tramos van arriba y grandes: andando, la parte de arriba es la que mejor se ve.
  - Las calorías las calcula K-Fitness (fórmulas del ACSM, con el último peso, la velocidad y la cuesta; incluyen las de reposo).
    Las de la cinta no se usan: no sabe cuánto pesa quien anda.
  - Enseña también la etapa de la ruta elegida, que avanza en directo. Se quita en Ajustes.
  - Topes de la app en Ajustes: 6 km/h y 6 % de partida.
  - Pantalla completa al hacer ejercicio, en Ajustes.
- Pendiente: horario del día (a qué hora toca cada cosa, según cuándo se ha comido y levantado), apuntar las comidas con su hora,
  y las cuestas de la ruta.
- Pendiente: dónde guardarla cuando no se usa, porque no cabe debajo de la cama. Mejor si se puede quedar montada
  delante de una pantalla.

### 6. Bicicleta estática

- No tiene Bluetooth: la resistencia (del 1 al 8), los minutos y, si los marca, los kilómetros se ponen a mano, en
  Ejercicio → Mi plan → Bici. Las calorías salen del peso y de la resistencia (MET del Compendio: 3,5 / 4,8 / 6,8 / 8,8).
  No avanza en la ruta.
- El cardio del día suma los minutos de caminar, correr y bici, también mezclados y en ratos. En Mi plan se puede cambiar
  la forma de hacerlo hoy («Hoy, caminar / correr / bici»); solo cambia el nombre, el muñeco y el botón.
- La cámara puede comprobar que se está pedaleando y contar las pedaladas y el tiempo.

### 7. Pulso: Amazfit Helio Strap (opcional, aparcado)

- Aparcado: de momento no se compra nada. La candidata es la Amazfit Helio Strap (unos 100 €), que emite el pulso por Bluetooth («Heart Rate Push», se activa en la app Zepp).
- Se leería desde el PC con el servicio estándar de pulso (0x180D / 0x2A37). Falta programarlo; se puede probar sin la banda, con un móvil que haga de pulsómetro (nRF Connect).
- Sin confirmar: si emite todo el día sin iniciar un entrenamiento.
- Los pasos y el sueño no salen por ahí: se quedan en la app Zepp. Para traerlos haría falta otra vía, sin decidir.

- Mediría el esfuerzo igual en cinta, bici y ejercicios, y mejoraría las pruebas y el cálculo de calorías.

### 8. Dieta

- Calorías y proteína de cada día según el perfil y el objetivo, con límites para que el déficit no sea excesivo.
- Se corrigen cada semana con la tendencia real del peso, en vez de fiarse de las calorías que dan las máquinas.
- Preferencias del usuario, que mandan en el menú:
  - Base de legumbres, verduras y fruta.
  - No suele tener carne ni pescado, ni cocinarlos. Puede comprar pollo y congelarlo, pero solo de vez en cuando.
  - Huevos y lácteos, sí: le gustan mucho. Atún, también. Tofu, no.
  - Recetas sencillas.
- La proteína sale sobre todo de las legumbres, de los huevos, los lácteos y el atún, completadas con
  cereales. El pollo congelado es un apoyo, no la base.
- Si se come poco de origen animal, vigilar la vitamina B12.
- Recetas según lo que quede del día y lo que haya en casa.
- **Menú de la semana y compra** (hecho; desde el PC y el móvil):
  - Cada día trae sus comidas recomendadas. Se marcan las que se van a hacer, y cada una se puede cambiar por otra.
  - De las marcadas sale lo que hace falta, sumando cantidades y raciones: si dos recetas llevan tomate, una sola línea.
  - En «Lo que tengo» se marca lo que ya hay en casa, y la lista de la compra se queda con lo que falta.
  - En la tienda se tacha desde el móvil. Lo comprado pasa a «Lo que tengo», y al hacer una receta se descuenta.
  - Lo básico (aceite, sal, especias) se marca como que siempre hay.
  - Se marca desde Hoy, Mañana y Semana; lo que ya ha pasado se ve rayado y sale de la cesta. La cesta se filtra por comida
    y por día.
  - Recetario de 104 recetas en `core/src/recetas.json`: comidas y cenas de cocina de casa, meriendas de picoteo y
    desayunos ligeros con el café. La carne, como mucho una vez por semana.
  - «No me gusta» por plato o por ingrediente (desde la receta y en Ajustes, Comida): no vuelve a salir y se cambia donde ya
    estaba.
  - «Hacer el doble»: se cocinan dos raciones y la otra queda como sobras en una comida o cena de los dos días siguientes,
    sin comprar ni cocinar.
  - «En casa»: lo comprado se apunta con la fecha y una caducidad según el producto; lo demás, a mano. Lo que caduca en dos
    días sale en Comida, Hoy («Gasta antes»), con recetas que lo usan para ponerlas hoy o mañana.
  - Cada comida por hacer dice si está todo en casa o qué falta. Lo que hay se reparte por orden: primero las comidas de la
    cesta, por fecha; después las demás con lo que sobre (si hay para la comida y no para la cena, a la cena le falta).
  - Falta: añadir recetas propias desde el programa.
  - La lista tiene que poder verse sin cobertura en la tienda.
- Para apuntar lo que se come:
  - Hecho: picoteo y café de un toque (puñados de frutos secos, café con leche), y las sobras de ayer.
  - Hecho: texto libre («dos huevos y una tostada»). Qwen4 (Llama-Swap, con turno de GPU Swap) lo separa en alimentos con
    gramos; las calorías salen de la tabla del recetario y, si el alimento no está, de lo que estime el modelo. Se
    corrigen los gramos antes de apuntar (`app/src/ia.rs`).
  - Hecho: elegir alimentos de una lista con sus gramos, sin el modelo (por si el PC está con un juego). La tabla tiene
    los ingredientes del recetario y unos 30 alimentos comunes que no salen en las recetas (`alimentos` en
    `core/src/recetas.json`), que también usa el modelo.
  - Foto del plato: descartada.
  - Código de barras con el móvil, en Open Food Facts.
  - Comidas y recetas guardadas, para repetirlas con un toque.
- Qwen4 puede proponer recetas, pero no decide calorías ni cargas.
- Valores de los alimentos: USDA FoodData Central (SR Legacy), de dominio público.

### 9. Avisos y descansos

- **Levantarse:** cuenta el tiempo seguido usando el PC por la actividad de teclado, ratón y mando. A los 50 minutos
  (ajustable) avisa y propone algo de 2 a 5 minutos: andar, estirar o unas pocas sentadillas.
- **Ejercicio del día:** avisa a las horas elegidas de lo que toca, y otra vez si se deja para luego.
- Si ya te has levantado, la cuenta vuelve a cero y no avisa.
- Tres niveles: primero una notificación pequeña; si se ignora, una tarjeta más grande; después, una ventana en el centro.
  Siempre se puede posponer, y queda apuntado cuántas veces.
  Se ocultan solos al cabo de 1, 2 y 5 minutos, salvo con el ratón encima, y cuentan como ignorados.
- Con un juego o un vídeo a pantalla completa, o en una llamada, no interrumpe de golpe: espera un poco, con un límite.
- Horas de silencio y pausa de un día.
- Lo que se hace en los descansos cuenta en el historial, junto a las horas sentado y el rato más largo sin levantarse.

**Bloqueo del PC (aplazado).** La idea era una pantalla propia encima de todo, con YouTube, Jellyfin y la música
permitidos y una salida de emergencia que quedase a la vista. Se retomará solo si los avisos no bastan.

### 10. Cámaras y detección de ejercicios

- **La postura la calcula el PC (hecho, 2026-12-15)** con las imágenes del móvil, en la CPU y dentro del ejecutable:
  carpeta `pose`, con `tract`: YOLOX encuentra a la persona y MediaPipe Pose saca los puntos. Unos 15 ms por imagen en un hilo; acierta también con
  gente tumbada (comparado con el original en cuatro fotos). Así valen móviles flojos. El móvil sabe calcularla también,
  por si BodyLink lo prefiere.
- **Varias cámaras (hecho):** Ajustes → Cámaras las busca por la red local, y cada una tiene nombre, sitio (zona de
  ejercicio, escritorio, cinta, otro) y vista (lateral, frontal, otra). Se reconocen por un identificador suyo, no por la
  dirección. K-Fitness las enciende al pedirlas y las apaga al acabar (`app/src/cameras.rs`); si la conexión se queda
  colgada, el móvil apaga la cámara solo en unos 20 segundos. Desde fuera de casa sale el esqueleto, nunca la imagen.
- **Instalar y actualizar desde K-Fitness (hecho, 2026-12-15):** Ajustes → Cámaras → «Instalar en un móvil» da un código
  QR y la dirección, y la ficha de cada cámara ofrece actualizar (desde la 0.4). Para sacar versión: subir `versionCode`,
  `gradlew assembleRelease` en `camara/` y `npm run tauri build`, que deja `K-Camara.apk` junto al ejecutable. Va
  firmada con la clave de pruebas de este PC: con otra clave habría que desinstalar y volver a instalar.
- **Dos versiones de K-Cámara (2026-12-15):** la completa (Android 10, 64 bits) y la ligera (desde Android 6, también de
  32 bits, 4 MB), que no calcula nada y solo manda la imagen. K-Fitness da a cada aparato la suya.
- **Saber si está en la silla (hecho, 2026-12-15):** la cámara con el sitio «Escritorio» se enciende al dejar de tocar el PC
  y busca a una persona (YOLOX tiny, `pose/src/people.rs`), sin esqueleto: sentado, de perfil y a oscuras el otro detector
  no ve a nadie, y aclarar la imagen no ayuda. Con la silla vacía 2 minutos, se ha levantado, aunque se toque el PC desde
  la cama; viéndole ahí, sigue sentado aunque no toque nada (`Chair` en `core/src/sitting.rs`). Sin cámara, como antes.
- **La cinta solo cuenta si se anda (hecho, 2026-12-15):** con una cámara que vea la cinta, el tiempo, los metros y las
  calorías suman solo mientras se ven pasos (`core/src/moves.rs`, `Steps`), y la sesión guiada espera. Probado andando y
  con los pies en los laterales. Sin cámara, o si se pierde, cuenta lo que marca la cinta, como antes. No para la cinta.
- **Mirar los ejercicios (18 de 28, `core/src/coach.rs`):** la Tabla enciende las cámaras de su sitio. Cuenta las
  repeticiones bien hechas (sentadillas, levantarse de la silla, zancadas, paso atrás, flexiones, fondos, puente y
  elevación de piernas) o para el reloj si se deja la postura (planchas, pared, rodillas arriba, escalador, boxeo), y
  dice los fallos en voz alta. Si no ve a nadie, espera; por tiempo, si se pide o si se pierde el móvil. Solo las
  sentadillas están probadas con una persona: el resto, con movimientos simulados. Para afinarlos, grabar los puntos y
  pasarlos con `cargo run -p kfitness-core --example repeticiones`.
- **Falta:** afinar cada ejercicio con grabaciones de verdad, los 10 que van por tiempo, y repartir los puntos a BodyLink por el enlace, con el nombre, el sitio y la vista de cada cámara.
- Cuenta repeticiones por los ángulos de las articulaciones y puede comprobar que estén bien hechas.
- Se empieza con pocos ejercicios y se van añadiendo:
  - Fáciles: sentadillas, flexiones, saltos de tijera, zancadas, elevaciones de rodillas y plancha (por tiempo).
  - Más difíciles: abdominales en el suelo y ejercicios con material que tape el cuerpo.
- Lo que la cámara no sepa detectar se marca a mano.
- Se pueden añadir varias cámaras. En pantalla se ve la imagen con el esqueleto encima.
- El vídeo se analiza al momento y no se guarda.

### 11. Móviles como cámaras

- Móviles dedicados solo a esto (vale uno viejo), siempre enchufados. Si lo permiten, con la carga limitada al 80 %.
- App pequeña de Android, porque una página web no puede despertarse sola:
  - En reposo: pantalla y cámara apagadas, solo una conexión mínima con el PC.
  - El PC la enciende a distancia cuando toca y la apaga al terminar.
  - El vídeo solo se manda cuando se abre la página para colocarla.
- **Hecho (2026-12-15), app mínima en `camara/`** (Kotlin, CameraX, MediaPipe Pose *lite*): cámara con el esqueleto
  encima, y `http://<móvil>:7120` para verla desde el PC, abierta a la red local sin contraseña. `camara/ver.ps1` la abre
  por cable. Medido en un POCO F2 Pro a 640×480: 30 por segundo, unos 60-95 ms desde la captura hasta tener los puntos;
  el cálculo, 9-18 ms con la GPU y 17-19 ms con la CPU. Compilar: `gradlew assembleRelease` en `camara/`.
- **Envío de puntos (hecho, 2026-12-15):** por UDP, sin vídeo, a quien los pida (`Envio.kt`); `camara/medir.py` los recibe
  y mide el retraso. Con alguien delante, dentro del móvil: 74 ms a 30 por segundo, 58 a 60, y 48 a 60 sin retoques de
  cámara ni imagen en el móvil (quitar los retoques no aportaba nada y ya no está). La wifi añade 2 ms, pero 60-90 si una
  descarga llena el enlace del PC.
- **Pantalla apagada (hecho, 2026-12-15):** la app es un servicio (`Servicio.kt`) que espera con la cámara apagada, la
  enciende al pedirle los puntos o abrir la página (unos 3 s) y la apaga a los pocos segundos de no pedirlos nadie.
  Probado en el POCO (Android 12), bloqueado y sin pantalla: 30 por segundo con 130 ms, o 40 con 97 ms si se le piden 60,
  porque con la pantalla apagada el móvil calcula más despacio. Al reiniciar, con Android 10 vuelve solo (probado en
  un Redmi Note 8 Pro, a los 44 s); desde Android 11 hay que abrir la app una vez.
- **Calcular en el PC (probado, 2026-12-15):** con `/crudo` el móvil manda solo la imagen (0,8 MB/s) y calcula el PC
  (`camara/pc.py`). POCO bloqueado, a 30 por segundo: 108 ms por cable, 115 por wifi y 122 calculando el móvil. Al PC le
  cuesta menos de medio hilo. Corriente de la batería (`camara/gasto.py`): en espera 99 mA, calculando el PC 563 y
  calculando el móvil 722.
- **Falta:** medir en un Redmi 9 y con el móvil caliente, y la batería de un móvil siempre enchufado. `camara/aligerar.ps1` deja un Xiaomi solo para hacer de cámara.
- Para añadir una cámara: código QR en el programa del PC y escanearlo con el móvil.
- Riesgo: Android limita encender la cámara en segundo plano. Hay que probarlo en el móvil concreto. En Xiaomi hay que
  configurar el inicio automático y quitar el ahorro de batería.

### 12. Voz durante el ejercicio: Libra TTS

- Explica el ejercicio al empezar, cuenta, avisa de lo que falta, corrige la postura si la cámara ve algo mal, anima y
  lleva los descansos.
- Las frases se graban por adelantado con Libra, pidiendo turno en GPU Swap, y se guardan como audio. Al entrenar solo
  se reproducen: suenan al momento, no ocupan la gráfica y funcionan aunque haya un juego o un modelo cargado.
- Muchas variantes de cada frase, sin repetir las recientes, para que no canse.
- Habla poco: los números y lo importante. Una corrección tiene prioridad sobre un ánimo.
- Baja el volumen de la música o del vídeo mientras habla.
- Ajustes: cuánto anima (nada, normal, mucho) y si cuenta en voz alta. Lo que dice sale también escrito.

### 13. Diseño

Maqueta en `docs/maqueta.html`. No debe parecer una plantilla genérica.

- **Idea:** cada pantalla es un mosaico de bloques, con uno lleno de color para lo principal, números grandes y un color
  por disciplina (fuerza, cardio, comida y peso). Está en `ui/src/bloques.css`. El muñeco animado sale en todas partes.
- **Temas (hecho):** en Ajustes, y cada dispositivo recuerda el suyo. Piscina (azul oscuro y turquesa, por defecto), Claro
  y Pabellón (verde petróleo y amarillo). Cambian colores, formas y tamaños, no la disposición. Están en
  `ui/src/temas.ts` y `ui/src/temas.css`. La sesión va en grande en todos, porque se mira de lejos.
- **Ejercicio → Mi plan (hecho, 2026-12-15):** lo de hoy en bloques llenos de color (Caminar y Tabla, que antes se
  llamaban «Cinta» y «Fuerza»; los identificadores internos siguen siendo `cinta` y `fuerza`). Debajo, «Hacer otra cosa»:
  Caminar, Correr, Bici y Tabla como iguales, cada una con la última vez y su panel (cinta guiada, apuntar a mano, sesiones).
  La Ruta tiene globos en las paradas y pueblos (altura, lo que falta y lo que se sube) y un perfil del terreno.
- **Enlace con BodyLink (preparado, 2026-12-15):** K-Fitness guarda la única conexión con la cinta y reparte sus datos
  a otros programas del PC por `127.0.0.1:7111` (líneas de JSON). Aceptan velocidad e inclinación con la cinta en marcha,
  arrancarla (solo quien está encima, con el mando; las sesiones de K-Fitness, nunca) y parar. Protocolo en `docs/enlace.md`. Pendiente: la bici (ESP32) y las cámaras por el mismo enlace.
- **Menú:** Hoy; Ejercicio (Mi plan, Ejercicios, Ruta, Progreso, Historial); Comida (Hoy, Mañana, Semana, Cesta con «En casa»); Salud (Medirme, Peso, Tensión), y
  los ajustes en un icono. En el móvil, fijo abajo, con las partes de cada sección como pestañas arriba.
- **Hoy:** el bloque grande dice qué toca ahora (levantarse, medirse, ejercicio o descanso), con su botón. Alrededor, el
  tiempo sentado (se llena según pasa y al pulsarlo apunta que te levantas), el peso, la próxima comida, la tensión y la
  semana.
- **Semana y menú:** un bloque por día; lo hecho o elegido, lleno de color.
- **Sesión:** un muñeco animado que hace el ejercicio a tu ritmo, con los músculos que trabajan resaltados. Al lado, el
  número enorme de repeticiones o segundos. Debajo, una calle por serie con una casilla por repetición, para ver lo hecho
  y lo que falta, y el ejercicio siguiente, también animado.
- **Sesión de cinta y bici:** el muñeco camina, corre o pedalea a la velocidad real. En vez de series, un perfil por tramos
  (calentar, ritmo, cuesta, aflojar) que se va pintando. Cinta: velocidad, distancia e inclinación. Bici: pedaladas por
  minuto que ve la cámara y resistencia, que se pone a mano; los metros se apuntan al acabar.
- **Muñeco:** cada ejercicio se define con unas pocas posturas y el resto se calcula. Añadir uno nuevo no exige dibujarlo
  entero ni descargar vídeos.

### 14. Mediciones: peso y tensión

El programa dice cuándo medirse, siempre a la misma hora y en las mismas condiciones, para que los datos se puedan
comparar.

- **Rutina de la mañana:** levantarse, ir al baño, sentarse 5 minutos, tomarse la tensión y pesarse. Antes de desayunar,
  del café y del ejercicio.
- **Peso:** cada mañana, con poca ropa o siempre la misma.
- **Tensión:** la primera semana, mañana y noche, con dos tomas separadas por un minuto. Después, una mañana a la semana.
  - Sentado, con la espalda apoyada, los pies en el suelo, el brazo a la altura del corazón y sin hablar.
  - Se guardan la alta, la baja y el pulso. Cuenta la media, sin el primer día, no un valor suelto.
  - Media de 135/85 o más en casa: recomendar consultarlo con el médico.
  - 180/110 o más en reposo: ese día no se propone ejercicio. Repetir la toma y, si sigue así, consultarlo.
- Si se salta una medición, no pasa nada: se espera a la siguiente, sin recuperarla a deshora.
- El aviso de la mañana sale en el PC a partir de las 10:30. Más adelante, con el despertador.
- El tensiómetro no tiene Bluetooth: se apuntan los números a mano.
- Guía ilustrada paso a paso, con el muñeco: postura, manguito, esperas con cuenta atrás y báscula.

### 15. Despertador con el PC (hecho)

- La Raspberry (`rpi/despertador.py`) solo enciende el PC, 4 y 2 minutos antes. Aprende la hora de K-Fitness mientras el
  PC está encendido.
- K-Fitness decide, una vez al día (el día empieza a las 5:00):
  - PC recién encendido, o encendido desde ayer sin nadie delante: música que sube poco a poco.
  - Alguien ya lo está usando: no suena, solo los buenos días con el resumen.
  - Reinicio: el día ya ha empezado y no se repite.
  - PC encendido a mano más de 30 minutos tarde: solo el resumen, cuando haya alguien.
- Hora, días, saltar mañana, volumen, carpeta de música y 10 minutos más. Se calla solo a los 30 minutos.
- Dejar la alarma del móvil como respaldo.
- Falta: el resumen con la voz de Libra, y el ejercicio del día cuando haya plan.

### 16. Web y KobaNet

- El programa sirve la misma interfaz en el puerto 7110, abierta a la red de casa. Desde fuera, `fitness.<dominio>`, con
  Authelia y WireGuard, y con su tarjeta dentro de KobaNet.
- Solo funciona con el PC encendido.

### Ideas de Weight Tracker (el programa del hermano del usuario)

`github.com/yogeshdasa-droid/weight-tracker`: Electron. Su autor da permiso para usar su código y lo que haga falta (lo dice
el usuario, 2026-12-13).

- **Hecho: agenda del día** (`core/src/agenda.rs`). Cada día de fuerza tiene dos ratos, la fuerza y la cinta, con su hora; si la fuerza
  pasa de 25 minutos se parte en dos. La hora se mueve si se acaba de comer (lo que se apunta en Comida, con su hora). Aviso 10
  minutos antes y a la hora, con «Vamos», «Más tarde» y «Hoy no»; sin respuesta, pasada una hora propone otra.
  - Racha por días cumplidos; descanso y «No me encuentro bien» ni suman ni rompen; un comodín por semana para el primer fallo
    (solo si hay racha que salvar). «No me encuentro bien», como mucho 2 días cada 14; desde el tercero cuenta como sin hacer.
  - En Hoy, la racha dice qué falta hoy para sumar, marca la semana (hecho, comodín, sin hacer, enfermo, descanso) y el
    siguiente objetivo. Si ayer quedó algo sin hacer, sale una vez arriba con lo que ha pasado con la racha.
    «Hoy no» y no acabar el día cuentan como fallo. Sin castigo de ejercicio extra (decisión del usuario).
  - La fuerza alterna los ejercicios por vueltas, primero los de pie y luego los de suelo (`ui/src/orden.ts`).
- **Hecho:** en Ruta se pueden corregir y borrar los paseos que suman en ella.
- **Hecho:** pueblos entre las paradas, que hacen los tramos más cortos, y alturas (`core/src/relieve.json`, lo genera
  `scripts/alturas.py`). Las paradas no se han tocado: son las de Weight Tracker.
- **Hecho: las cuestas de la sesión de cinta son las del terreno** (`core/src/relief.rs`), hasta el 15 %; cuesta abajo, llano. En las
  subidas baja el ritmo, y al calentar y aflojar se hace media cuesta. En Ajustes se quita o se cambia el tope.
  Las pendientes son aproximadas: un punto cada 200 o 300 m, medidas en trechos de 400 m.
- **Rutas:** los kilómetros de la cinta avanzan por un recorrido real (Alpujarra, Camino de Santiago), con mapa y GPX.
- **Caminar juntos** (hecho en K-Fitness, falta probarlo con Weight Tracker): misma ruta, ánimos y un interruptor para cada
  cosa que se comparte. Formato en `docs/CAMINAR-JUNTOS.md`. Faltan el peso y la tensión, cifrados.
- **Cerrar el día:** por la tarde, decir cuánta proteína falta y con qué completarla.
- **Previsión del peso** y aviso de estancamiento (la media casi no se mueve en 3 semanas).
- **Resumen de los lunes** e **informe en PDF**, útil para el médico.
- **Logros:** los propios, hechos. Faltan los comunes con el hermano.
- **Medidas** (cintura).

### Extras

- Ver un recorrido mientras se anda: Street View (saltos de unos 10 m entre fotos) o el mapa 3D fotorrealista de
  Google, más fluido. Con la altura de la ruta, la cinta podría subir la inclinación sola. Mirar antes los límites y
  el precio de la API.

## Orden

Pruebas previas, en pequeño, porque son las que podrían cambiar el diseño:

- **Hecho:** Bluetooth de la cinta (FTMS).
- Postura en la CPU desde Rust.

Fases:

1. Avisos para levantarse, perfiles, asistente, historial y báscula.
2. Cinta, y bicicleta a mano.
3. Pruebas físicas, plan semanal y sesión guiada, con animaciones y voz.
4. Dieta.
5. Cámaras y detección de ejercicios, con las correcciones por voz.
6. Extras, y el bloqueo si al final hace falta.

## Pendiente de decidir o comprobar

- Qué móvil o móviles se usan como cámara: marca, modelo y versión de Android.
- Dónde se guarda la cinta.
- Si se compra la pulsera.
- Si el tensiómetro es de brazo o de muñeca.

Es una ayuda para entrenar y comer mejor, no sustituye a un médico.
