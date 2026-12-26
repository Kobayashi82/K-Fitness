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
- Más o menos la mitad de los días de cardio van por kilómetros en vez de por minutos (al azar, fijo para cada fecha):
  los minutos de ese día a su ritmo de andar, de medio en medio km. Hecho es llegar, al 100 %, en minutos o en km. La bici
  se pide siempre en minutos y cuenta según los minutos de ese día.
- El ritmo de andar es el suyo de verdad: el de las cuatro semanas de antes (`walk::pace`), no uno fijo. Se mira al empezar
  cada semana, para que lo ya propuesto no cambie a mitad. Hasta que hay una hora andada, 4 km/h (`START_PACE`).
- **Hecho** (`core/src/plan.rs`): primero el asistente (salud, molestias, tiempo y tres pruebas cortas); sin él no se propone
  nada. Da un escalón por zona: piernas, brazos, abdomen y espalda. Sube con cada semana cumplida, y al acabar una sesión
  cada zona sube o baja uno como mucho, según se diga que fue dura o fácil y según lo hecho (`plan::feedback`): menos del
  75 % de lo pedido baja; todas las series un 20 % por encima, sube. Con agujetas o una lesión en esa zona no sube. Si algo
  cambia, se dice al guardar. Los ejercicios parecidos se van alternando.
- Cada cuarta semana es más suave de verdad: repite los ejercicios de la anterior con cuatro quintas partes.
  Si alguna respuesta de salud lo aconseja, plan muy suave hasta consultarlo. Las pruebas se repiten a las 4 semanas.
- **Hecho:** catálogo de 28 ejercicios animados en su propia página, para hacerlos sueltos, y sesiones a medida. Con
  buscador (2026-12-16, `ui/src/busca.ts`): sin acentos, por nombre, músculo, material, «suelo» o «de pie» y otros nombres
  (squat, plank…); también al montar una sesión.
- **Hecho: estiramientos** (2026-12-19, `core/src/stretch.rs`, `core/src/estiramientos.json`, `ui/src/Estirar.tsx`). 14, guiados con
  muñeco y voz, sin cámara: 30 segundos, con cada lado los que lo piden. Son opcionales: no cuentan para la racha, los minutos de la
  semana ni el plan. Se ofrecen en Hoy y en Mi plan hasta 90 minutos después de hacer algo (tabla, caminar, correr o bici), y al acabar
  una sesión; van con lo que se ha trabajado y con las molestias del asistente, primero los de pie. «Ahora no» los quita hasta el
  siguiente ejercicio. El catálogo está en Ejercicio → Ejercicios → Estiramientos. Tienen su parte en el historial, las estadísticas,
  los logros y el coach, y dan un punto por minuto (diez al día como mucho).
- **Hecho: «Me he hecho daño»** (2026-12-20; `core/src/injury.rs`). En Hoy, la tirita de la racha: ampolla, pie, pierna, rodilla, mano,
  hombro o espalda, y si molesta o duele mucho. Dura hasta «Ya estoy bien», y cada 3 días (2 si duele mucho) pregunta cómo va.
  - Cada ejercicio dice si la carga (fuera: entra otro que no, mejor de la misma zona) o la toca (más suave, o fuera si duele
    mucho). El cardio pasa a la forma que no la cargue (con una ampolla, la bici), más corto o, si no hay ninguna, se quita.
  - Lo que se quita del plan ni rompe la racha ni quita puntos; lo que queda sigue contando, y lo hecho antes de hacerse daño vale.
  - Al curarse, 3 días más suaves y sin correr (7 si ha durado una semana o más). También cuenta en los estiramientos y en el coach.
  - La cinta guiada también se adapta (`Hurt::belt`, `guide::careful`): en llano, a su ritmo y sin ratos rápidos; al curarse,
    cuestas de hasta el 4 %. No deja elegir correr, y lo que se haga esos días no le enseña a la app a ir más despacio.
- **Hecho: aviso de demasiado de golpe** (2026-12-22, `agenda::load_of`). Si en dos días se anda al menos el doble de lo del plan,
  más de una hora de más y la mitad más que lo suyo de cuatro semanas, Hoy lo dice (y la tarjeta de la lesión, si es de pierna o
  pie). No quita nada.
  - Si duele mucho varios días o dura más de 10, aconseja consultarlo.
- El asistente sale solo al abrir el programa si aún no hay plan. `scripts/empezar-de-cero.py` deja el programa como recién
  estrenado (perfil y ajustes se quedan; antes hace una copia).
- **Hecho: agujetas** (2026-12-19). Se dicen con su icono en la racha de Hoy, y valen para ese día (al principio lo preguntaba; lo quitó él el 2026-12-20). Con agujetas, menos
  series y repeticiones en esa zona (`plan::soften`), estiramientos de 20 segundos y, si son las piernas, no se propone correr. Si duele
  mucho, esa zona ni se trabaja ni se estira ese día: entra otra. Estirar apenas quita las agujetas, y el programa no dice lo contrario.
- Orden de una sesión (`train::order`, el mismo en `ui/src/orden.ts`): primero los de pie y luego los de suelo, y sin dos
  seguidos de la misma zona si se puede. Las tablas del plan salen así, y al montar una sesión lo hace el botón «Ordenar».
  Al hacerla, una serie de cada ejercicio por vuelta.
- **Voz:** Aliya y Sam, de Libra, estilo alegre (`cheerful`) y sin efectos. En Ajustes se elige una, o «Al azar» (una
  distinta o no en cada sesión). Guion en `ui/src/voz-guion.json`, cuándo habla en `ui/src/voz-logica.ts` y grabador en `scripts/voz.py`:
  `python scripts/voz.py grabar Sam --voz sam --estilo cheerful` graba el guion entero (si cambia una frase, borrar antes su WAV y su JSON de `voz-obra`, y repetirlo
  con las dos). `python scripts/voz.py faltan` graba solo lo que falte en las voces que hay: frases nuevas y los sitios de las rutas. El
  programa lo lanza solo (`voice::record_missing`) al arrancar, al añadir una ruta y cada hora, si K-Lab está abierto. Las grabaciones no están en el repo. Mientras habla, la música del PC baja al 30 % (`app/src/duck.rs`, mezclador de Windows por aplicación; solo en la ventana).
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
- Cinta, separando caminar y correr por la velocidad del momento (correr, desde 7 km/h): lo corrido se cuenta mientras se
  anda y, si en una sesión hay de las dos cosas (más de un minuto de cada), se guardan dos actividades. A mano o al
  corregir un paseo no hay datos de cada momento, y va por la media.
- Bicicleta estática.
- Comidas y calorías.
- Lo que se haga fuera del plan también cuenta.
- **Hecho:** «Hoy» en Ejercicio (2026-12-18, `HechoHoy` en `ui/src/Historial.tsx`): los totales del día y todo lo hecho, lo último
  primero; los ejercicios de una misma sesión van juntos. Cada cosa en su tarjeta, con el muñeco y las cifras grandes. Lo andado y
  lo corrido en un mismo rato de cinta van en una (`activities.part_of`). Las calorías de los ejercicios
  se estiman por su dificultad, el tiempo y el peso (`exercise_met` en `core/src/activity.rs`), y van con «unas». Se corrige igual que en el Historial.
- **Hecho:** «Historial» de ejercicio como diario (2026-12-17): filtros Todo, Cardio, Fuerza o un ejercicio (con su gráfica),
  semanas con sus totales y cada día con lo suyo. Tocando lo principal se corrige (km y minutos, o las repeticiones de cada
  serie; `activity::fix`) o se borra. Los totales y gráficas de todo el tiempo están en Progreso → Estadísticas.
- **Hecho:** lo comido se puede corregir (nombre y lo que lleva) sin cambiar la hora: lo de fuera del menú y la otra cosa
  puesta en lugar de una comida (`agenda::fix_eaten`, orden `fix_eaten`).
- Lo comido fuera del menú o en lugar de una comida lleva un nombre corto (el que se enseña) y lo que se escribió, que es lo
  que lee la IA (`eaten.detail`, `Custom.detail`). Al calcular, si no hay nombre, la IA propone uno (`title`).
- **Hecho** (2026-12-20): la gráfica de un ejercicio lleva un punto por día, con todo lo de ese día junto (`porDia`); las del peso y las medidas del cuerpo, con la media del día, y en las medidas la línea pasa por los puntos. En «Hoy», los
  estiramientos van en su sitio por la hora. El orden, los filtros y el periodo de las gráficas se recuerdan en cada aparato
  (`ui/src/recuerda.ts`): una pantalla nueva con filtros lo usa en vez de `useState`.
- **Hecho** (2026-12-20): lo comido se puede apuntar a la hora de su comida («En el desayuno»: 9:00, 14:00, 18:00 y 21:00, `haceDe`
  en `ui/src/api.ts`); si esa comida ya ha pasado, es lo que sale puesto, y «He comido esto» también usa esa hora.
- **Hecho** (2026-12-20): el mismo texto da siempre las mismas calorías: la IA calcula sin azar, con cantidades fijas para los cafés,
  y lo calculado se guarda (texto `food-guesses`, `Saved` en `app/src/ia.rs`) hasta que cambien el modelo o las instrucciones.
  Lo que no está en la tabla (churros) conserva sus primeras cifras se escriba como se escriba. La leche es entera si no se dice otra.
- **Hecho** (2026-12-20): en la semana de Mi plan, lo que se quedó sin terminar en un día pasado lleva borde rojo (no si se estaba malo o de viaje). Cada día lleva el color y la marca de la racha de Hoy (hecho, sin hacer, comodín, malo, de viaje; estadoDe y MARCA en ui/src/Plan.tsx).
- **Hecho:** «Progreso» (`core/src/progress.rs`), todo calculado del historial. Estadísticas: arriba lo que no depende del periodo
  (racha, esta semana y calendario de medio año); luego, por semana, mes, año o siempre, cuatro cifras comparadas con el
  periodo anterior si hay datos, minutos por día, semana o mes (cardio y fuerza, raya de 150 min de la OMS), fuerza por
  zonas, cada ejercicio con su mejor serie y cómo ha subido, récords andando y silla.
  236 logros (también los de Weight Tracker, los de ir juntos y los secretos) con lo que falta para cada uno, y aviso de los nuevos hasta que se cierra. Las rachas van por semanas, con 3
  días activos, para que un descanso no las rompa. No se premia bajar de peso. Los de la silla, las mediciones y la comida no se comparten.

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
  - Si se para (salta la llave, se apaga) y se vuelve a andar antes de 10 minutos, es el mismo paseo (visto el 2026-12-21: dos
    paseos con 54 segundos entre medias). El primer trozo se guarda al parar y al acabar se cambia por el entero (`Walk::joined`).
  - Desde el 2026-12-21 se guarda la velocidad y la cuesta cada 10 segundos (`Walk::trace`, columna `activities.trace`). En
    Ejercicio → Hoy la cuesta se dice como fue («18 min en llano y 1 min al 15 %», no la media), y un icono abre su gráfica de
    líneas (la del peso, `Grafica rato`). En el Historial, la frase. Los de antes solo tienen la media: «cuesta media del…».
  - Solo admite un programa a la vez: en Ajustes se puede soltar para usar otra aplicación.
- **En pausa** la cinta manda por FTMS lo mismo que parada (todo a cero) y al seguir recupera la cuenta. Por eso la app lee el
  estado por FitShow (0xFFF1, dos por segundo): 0 parada, 2 cuenta atrás, 3 en marcha, 4 frenando, 10 en pausa. Solo lo manda si
  también se escuchan los datos de FTMS (0x2ACD). Para ver si se corta: `--example cinta_app`.
  - A veces dice «parada» y al seguir trae la cuenta de antes (visto el 2026-12-18: la sesión guiada saltaba al final y el
    paseo se guardaba dos veces). Por eso nunca se suma más tiempo del que ha pasado de verdad (`treadmill::SLACK`).
- **Hecho: sesión guiada** (`core/src/guide.rs`, `ui/src/SesionCinta.tsx`). Por tiempo o por distancia, con cinco tipos de sesión que se
  turnan. «Vamos» en la app y arrancar con el botón de la cinta; entonces la app lleva la velocidad y la inclinación.
  - La app nunca la arranca. Si se para, espera, y al arrancar sigue en el mismo punto, a cualquier hora de ese día. Otro día hay que
    pulsar «Seguir».
  - Lo que se cambie con los botones se respeta y vale para el resto de la sesión. Ajusta las siguientes con lo que
    se ha llevado la mayor parte del tiempo (`Guide::usual`, la mediana por tiempo): un rato corto a +3 km/h no cuenta como todo a +3. Con las
    cuestas de la ruta, lo cambiado en la cuesta se aprende aparte (`Level::ground`) y se suma a las suyas.
  - Al acabar no para de golpe: baja a 2 km/h y luego a 1,5, en llano, 100 segundos en total (`State::Cooling`). «Parar ya» la para
    al momento, y «Terminar» antes de acabar, también.
  - El tiempo que se lleva y el que queda, siempre en HH:mm:ss; por distancia, el que queda es a ese ritmo.
  - La gráfica enseña las velocidades y cuestas que va a poner de verdad, con ese ajuste y sus topes (`Guide::real`); los tramos
    pasados, como fueron. A la derecha del mensaje, en dos filas, la diferencia con lo previsto.
  - «Lo previsto» (sale si se ha tocado algo) olvida lo cambiado con los botones y el programa vuelve a llevarla.
  - Con «Cuestas de la ruta» (se elige al prepararla), la cuesta es la de la ruta desde donde se va. Corriendo, los ratos
    andando siguen la ruta y el trote va como mucho al 2 %. Con las cuestas del plan, el trote va al 1 %, los ratos andando a media cuesta
    de su nivel y lo que sobra, cuesta y llano cada 2 minutos.
  - Al prepararla se elige también la ruta en la que cuenta (la misma para todo), o «Ninguna»: entonces lo de la cinta
    va al historial sin avanzar ninguna ruta, con las cuestas del plan.
  - Al terminarla sale el resumen; si se cortó antes, «Seguir» la retoma donde iba (lo andado y el tramo se quedan, y el
    nivel no se ajusta dos veces). Salir del resumen la cierra: no vuelve a salir.
  - Una cortada antes de acabar se guarda ese día: al volver a la cinta sale «Sigue donde lo dejaste», en el tramo en que
    iba. Empezar otra la olvida.
  - «Seguir luego» quita la pantalla; al arrancar la cinta vuelve a salir sola.
  - En marcha, las cifras y los tramos van arriba y grandes: andando, la parte de arriba es la que mejor se ve.
  - Las calorías las calcula K-Fitness (fórmulas del ACSM, con el último peso, la velocidad y la cuesta; incluyen las de reposo).
    Las de la cinta no se usan: no sabe cuánto pesa quien anda.
  - Enseña también la etapa de la ruta elegida, que avanza en directo. Se quita en Ajustes.
  - Topes de la app en Ajustes: 6 km/h y 6 % de partida.
  - Pantalla completa al hacer ejercicio, en Ajustes.
- Pendiente: dónde guardarla cuando no se usa, porque no cabe debajo de la cama. Mejor si se puede quedar montada
  delante de una pantalla.

### 6. Bicicleta estática

- No tiene Bluetooth: la resistencia (del 1 al 8), los minutos y, si los marca, los kilómetros se ponen a mano, en
  Ejercicio → Mi plan → Bici. Las calorías salen del peso y de la resistencia (MET del Compendio: 3,5 / 4,8 / 6,8 / 8,8).
  No avanza en la ruta.
- El cardio del día suma los minutos de caminar, correr y bici, también mezclados y en ratos. En Mi plan se puede cambiar
  la forma de hacerlo hoy («Hoy, caminar / correr / bici»); solo cambia el nombre, el muñeco y el botón.
- **Se puede quitar** (2026-12-24, Ajustes → Cinta y bici → «Bici»; puesta de serie). Sin ella, los días de bici tocan andando y los
  de correr siguen igual; no sale en el plan, ni en «Hacer otra cosa», ni en los logros por conseguir, ni la propone el coach. Si por
  una lesión solo le iba la bici, ese día no hay cardio y no cuenta como fallo. Lo ya hecho se queda en el historial.
  Dato `no_bike` de los ajustes; lo miran `injury::Hurt` (las formas de hacer el cardio) y, por él, el plan y la agenda.
- Correr en la cinta (2026-12-17): sesión guiada de trote y andar para quien empieza (`guide::build_run`): calentar 5 min
  andando, ratos de trote a su ritmo de correr (7 km/h al principio, aprende de los botones) con ratos andando entre medias,
  aflojar 3 min; lo que sobra del tiempo, andando. Empieza con 6 × (1 min trotando + 2 andando) y cada sesión de correr
  terminada sin bajarla pasa al escalón siguiente, hasta 25 min seguidos. Tope propio en Ajustes → Cinta y bici (8 km/h).
- La cámara puede comprobar que se está pedaleando y contar las pedaladas y el tiempo.

### 7. Pulso: Amazfit Helio Strap (opcional, aparcado)

- Aparcado: de momento no se compra nada. La candidata es la Amazfit Helio Strap (unos 100 €), que emite el pulso por Bluetooth («Heart Rate Push», se activa en la app Zepp).
- Se leería desde el PC con el servicio estándar de pulso (0x180D / 0x2A37). Falta programarlo; se puede probar sin la banda, con un móvil que haga de pulsómetro (nRF Connect).
- Sin confirmar: si emite todo el día sin iniciar un entrenamiento.
- Los pasos y el sueño no salen por ahí: se quedan en la app Zepp. Para traerlos haría falta otra vía, sin decidir.

- Mediría el esfuerzo igual en cinta, bici y ejercicios, y mejoraría las pruebas y el cálculo de calorías.

### 8. Dieta

- Calorías y proteína de cada día según el perfil y el objetivo, con límites para que el déficit no sea excesivo.
- Se corrigen con la tendencia real del peso (`forecast::fix`), en vez de fiarse de las calorías que dan las máquinas: si baja
  más del 0,8 % por semana, hasta 300 kcal más; si lleva tres semanas parado queriendo bajar, 100 menos. Las seis primeras
  semanas no se tocan, porque al principio se pierde sobre todo agua.
- El recorte es del 15 % con un IMC de 25 o más y baja poco a poco hasta cero al llegar a 24 (`menu::cut`).
- Preferencias del usuario, que mandan en el menú:
  - Base de legumbres, verduras y fruta.
  - Carne y pescado, de vez en cuando (2026-12-21): pollo, pavo, ternera, lomo, pinchitos, merluza, gambas,
    caballa, sardinas. No: salmón, bacalao, mejillones, sepia, calamar, carne picada, pollo asado, chuletas ni cortes caros.
  - Huevos y lácteos, sí: le gustan mucho (el menú pone unos dos huevos al día). Atún, también, pero sin pasarse (mercurio). Requesón y tofu, no.
  - Recetas sencillas.
- La proteína sale sobre todo de las legumbres, de los huevos y los lácteos, completadas con cereales. La carne y el
  pescado son un apoyo, no la base.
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
  - Qué plato va en cada comida lo decide `core/src/menu/rate.rs`: cada uno tiene un coste y se pone el más barato. Cuenta lo
    que completa la proteína y la fibra del día, lo que hay en casa (más si caduca), que no lleve lo mismo que el de al
    lado (tampoco huevo en el desayuno y en la merienda) y lo que hace que no se come. Si en los desayunos apunta café, los desayunos son con café.
  - Un plato no se repite en una semana, tampoco al pasar de una a otra ni entre comida y cena. Cuenta lo comido de verdad:
    si lo apuntado a mano nombra un plato del recetario, ese plato también. Lo que quede por comer y lo repita se cambia
    solo (`menu::vary`), salvo lo elegido a mano, lo de la cesta y las sobras.
  - «Cambiar por otra» enseña una lista para elegir, con lo que lleva cada una y lo que faltaría comprar.
  - «Proponer otros platos» (Semana) rehace los días desde mañana sin tocar lo que ha elegido él (`menu::remake`).
  - Recetario de 163 recetas en `core/src/recetas.json`: comidas y cenas de cocina de casa, meriendas de picoteo y
    desayunos ligeros con el café (150 ml de leche entera, lo mismo que cuenta la IA). Carne o pescado (atún incluido), como
    mucho un plato al día y unos cuatro o cinco por semana; atún, tres o cuatro; y que vaya cambiando de uno a otro.
  - Comida → Recetas (2026-12-21): todas las recetas, con buscador por nombre o alimento, filtros (para qué comida, con lo
    de casa, lo que caduca, rápidas, mucha proteína, ligeras, sin carne ni pescado, las suyas, las que no le gustan) y orden.
    Cada una se abre y se pone en una comida que quede de los próximos 7 días («Ponerla en el menú», `menu_set`).
  - Sus recetas («Añadir receta»): a mano o contándola y la IA la rellena (`recipe_draft`, mismo modelo y tabla que «Otra
    cosa»); lo que no está en la tabla va como `extra` con sus valores por 100 g. Se guardan en `my_recipes`
    (`core/src/menu/mine.rs`) y entran en el menú como las demás. Al borrarla se retira: lo comido la conserva y lo que
    queda por comer con ella pasa a otro plato.
  - Los valores son los de lo que se compra aquí: el yogur griego es el cremoso (unos 10 g de grasa y 3,6 de proteína), la
    mozzarella de bola es la fresca y la leche de las recetas, entera. Para la proteína sin cocinar, el skyr.
  - La fruta y la verdura de temporada (fresas, caquis, uvas, mandarinas, espárragos trigueros) salen menos fuera de ella
    (`in_season` en `rate.rs`), sin prohibirlas.
  - Desayuna café si lo dicen sus diez últimas mañanas: lo apuntado en el desayuno o el botón del café antes de las 12.
  - «No me gusta» por plato o por ingrediente (desde la receta y en Ajustes, Comida): no vuelve a salir y se cambia donde ya
    estaba.
  - «Hacer el doble»: se cocinan dos raciones y la otra queda como sobras en una comida o cena de los tres días siguientes,
    sin comprar ni cocinar, o sin sitio todavía («Ya lo decidiré»).
  - «Ha sobrado»: en una comida o cena ya hecha (también si fue otra cosa), una ración queda para otro día.
  - Las raciones sin sitio salen en Comida → Hoy, «Sobras», hasta tres días: se elige para qué comida o «Ya no queda». Si en
    esa comida al final va otra cosa, la ración vuelve a «Sobras» (`menu.portions`, `menu.gone`, `menu.leftover_of`).
  - «En casa»: lo comprado se apunta con la fecha y una caducidad según el producto; lo demás, a mano. Lo que caduca en dos
    días sale en Comida, Hoy («Caduca pronto»), en una línea, y debajo tres platos que gastan lo más posible a la vez: se
    elige uno y para qué comida. Lo que ya gasta una comida puesta lleva una marca. Lo caducado hace más de tres días solo
    se ve en «En casa».
  - La comida y la cena de un día se cambian una por otra (`menu::exchange`); los platos de una valen para la otra.
  - Cada comida por hacer dice si está todo en casa o qué falta. Lo que hay se reparte por orden: primero las comidas de la
    cesta, por fecha; después las demás con lo que sobre (si hay para la comida y no para la cena, a la cena le falta).
  - Hecho: la lista se ve y se tacha sin cobertura en la tienda; lo tachado se manda al volver la conexión.
- Para apuntar lo que se come:
  - Hecho: picoteo y café de un toque (puñados de frutos secos, café con leche). Los botones se
    añaden, cambian, ordenan y quitan en Ajustes → Comida: de la tabla (en piezas o gramos) o, si no está, con las
    calorías a mano o calculadas por la IA (`core/src/snacks.rs`, `ui/src/Picoteo.tsx`).
  - Hecho: texto libre («dos huevos y una tostada»). Qwen4 (Llama-Swap, con turno de GPU Swap) lo separa en alimentos con
    gramos; las calorías salen de la tabla del recetario y, si el alimento no está, de lo que estime el modelo. Se
    corrigen las cantidades antes de apuntar (`app/src/ia.rs`). Lo que se come por piezas (huevos, tostadas, yogures,
    fruta) sale en piezas, con el peso de una que da el modelo, y se puede pasar a gramos y al revés tocando la unidad.
    De la lista, salen en piezas los que tienen una pieza para comer (huevo, yogur, lata de atún…), no los envases de
    compra (bolsa, paquete, tarrina…).
  - Hecho (2026-12-16): «Otra cosa» en lugar de una comida del menú, en el mismo panel (Hoy y su tarjeta en Comida → Hoy):
    se escribe o se elige, la IA o la tabla dicen lo que lleva, y se elige «Aún no» (solo la cambia: ni se compra ni se
    cocina la receta) o «Ya lo he comido» con la hora. Un botón vuelve a la receta y quita lo apuntado (`menu.custom`,
    órdenes `menu_other` y `menu_restore`). Las acciones de cada comida son iconos con su texto de ayuda.
  - Hecho (2026-12-20): al comer «Otra cosa» (o algo fuera del menú) se descuentan de «En casa» los alimentos de la tabla
    que lleva, salvo con «No gastar lo de casa» (comido fuera o de otro). Al quitarlo, corregirlo o volver a la receta,
    vuelve justo lo descontado (`eaten.home`, `menu::use_home`). Las sobras no gastan otra vez. El picoteo no descuenta.
    Lo que gasta una receta también se guarda (`menu.used`): al desmarcarla vuelve lo que se descontó, no lo que pedía.
  - Hecho (2026-12-20): «Ajustar» una receta (`core/src/menu/adjust.rs`, `ui/src/Ajustar.tsx`, orden `menu_adjust`):
    añadir, quitar o cambiar cantidades, de la tabla o, si no está, con la IA. Cambia lo que lleva, la compra, la despensa,
    las sobras y, si ya estaba comida, lo apuntado. Solo para esa comida (`menu.tweak`) o, con «Hacerla siempre así», para
    todas las veces (`recipe_tweaks`; lo hecho o pasado no cambia).
  - Hecho (2026-12-22): las sobras también se ajustan (pisto con patatas en vez de huevo): lo demás sigue con las cantidades
    de su plato, de casa solo se gasta y se compra lo añadido, y lo quitado vuelve si se había gastado. Si luego se cambia
    el plato, sus sobras lo siguen, menos en lo que ya era suyo.
  - Hecho (2026-12-22): «Comes algo distinto» empieza por «El mismo plato, cambiándole algo» (`ui/src/OtraCosa.tsx`) y enseña
    las sobras marcadas, de hoy o de los tres días de antes (antes salía todo lo comido ayer): al tocar una, va a esa
    comida. En «Algo fuera del menú», una ración de sobras se apunta sin gastar otra vez (`eaten.home`, `leftover`).
  - Hecho (2026-12-22): lo escrito a mano se corrige sobre la lista de lo que lleva, sin calcularlo todo otra vez. Se guarda
    también lo que no está en la tabla (`Custom.extra`); si la lista de algo antiguo no cuadra con sus calorías, no sale.
  - Hecho (2026-12-22): el nombre de lo ajustado se dice normal (`core/src/menu/title.rs`): lo que se quita se cambia por lo
    que se añade («Pisto con patatas»), o desaparece («Pisto»); lo que no sale en el nombre va con «y» o «, sin». «Ajustar»
    lo propone en «Nombre» (`menu_name`) y se puede escribir otro (`Tweak.name`); las sobras siguen el nombre de su plato.
    Las sobras ya no enseñan los minutos de la receta.
  - Hecho (2026-12-20): con otra cosa puesta, la ficha enseña arriba lo que se come y deja plegada la receta del menú.
  - Hecho (2026-12-16): hidratos, grasa y fibra por 100 g de toda la tabla (`nutrientes` en `recetas.json`, USDA
    aproximado) además de kcal y proteína; la IA también los estima. Cada comida dice kcal, proteína y fibra; la receta,
    también hidratos y grasa. Lo comido guarda los cuatro (`eaten.carbs/fat/fiber`). Fibra de referencia: 25 g (EFSA).
  - Hecho: elegir alimentos de una lista con sus gramos, sin el modelo (por si el PC está con un juego). La tabla tiene
    los ingredientes del recetario y unos 30 alimentos comunes que no salen en las recetas (`alimentos` en
    `core/src/recetas.json`), que también usa el modelo.
  - Foto del plato: descartada.
  - Código de barras con el móvil, en Open Food Facts.
  - Comidas y recetas guardadas, para repetirlas con un toque.
- Qwen4 puede proponer recetas, pero no decide calorías ni cargas.
- Valores de los alimentos: USDA FoodData Central (SR Legacy), de dominio público.

### 9. Avisos y descansos

- **Levantarse:** cuenta el tiempo seguido usando el PC por la actividad de teclado y ratón, y por la cámara del escritorio si la hay (§10). A los 50 minutos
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

Hecho el 2026-12-15. El vídeo se analiza al momento y no se guarda. La imagen se ve también
fuera de casa, detrás de Authelia; con «Solo el esqueleto» no se envía.

- **La postura la calcula el PC,** en la CPU y dentro del ejecutable (carpeta `pose`, con `tract`): YOLOX tiny encuentra a
  la persona y MediaPipe Pose saca los 33 puntos. Unos 16 ms por imagen en un hilo siguiendo a alguien. Acierta también
  con gente tumbada. Así valen móviles flojos y viejos.
- **Casi todos los ejercicios, 21 de 28, en 3D y en la gráfica** (2026-12-20, `pose/src/solid.rs`): RF-DETR medium encuentra a la persona e
  InstantHMR medium saca el cuerpo en 3D, con DirectML. Unos 38 ms por imagen y 500 MB de VRAM, así que no pide turno a K-Lab. Se
  aprende dónde está el suelo de verle de pie (`Floor`), y con eso se mira el cuerpo siempre de perfil (`aside` en `moves.rs`):
  las reglas de siempre valen desde cualquier sitio. Las sentadillas van por los muslos y las zancadas por las rodillas
  (`Coach::thighs`). Siguen con MediaPipe talones, escalón, encimera, patada, plancha alta, pared y boxeo (`coach::solid` dice
  por qué). El 3D no ve rectos del todo los codos ni las rodillas, así que tiene sus límites, puestos entre el muñeco que lo hace
  bien y el que lo hace a medias (`node ui/test/entrenador.ts 3d`), no con lo que haga quien está empezando. Se cargan al
  empezar la serie y se sueltan al minuto sin usarlos; mientras cargan, o si fallan o la gráfica va lenta, sigue MediaPipe.
- **Los archivos del 3D** no van en el repo ni en el ejecutable (los pesos de InstantHMR no permiten uso comercial). Van en `bin/modelos`:
  `instanthmr-medium-fit2.onnx` y `mhr-body.onnx` (Hugging Face, `momolesang/InstantHMR`), `rfdetr-medium.onnx` (el
  `onnx/model.onnx` de `onnx-community/rfdetr_medium-ONNX`), y `onnxruntime.dll` y `DirectML.dll` (del paquete de Python
  `onnxruntime-directml` 1.24.4). Sin ellos, todo funciona como antes.
- **Varias cámaras:** Ajustes → Cámaras las busca por la red local. Cada una tiene nombre, sitio (ejercicio, cinta, los dos,
  escritorio, otro) y vista (lateral, frontal, otra), y se reconoce por un identificador suyo, no por la dirección. Se
  encienden solo las del sitio que hace falta (`app/src/cameras.rs`).
- **La cinta solo cuenta si se anda** (con Ajustes → Cinta y bici → «Contar con la cámara», apagado desde el 2026-12-21: con poca
  luz se dejó 15 minutos; sin él cuenta lo que marca la cinta y su cámara no se enciende): tiempo, metros y calorías suman mientras se ven pasos (`Steps` en
  `core/src/moves.rs`), y la sesión guiada espera. Quieto en los laterales, el pie de detrás tiembla en la imagen como si
  anduviera: solo valen los pasos si también va y viene el que mejor se ve. Tarda unos 4 segundos en saber que se ha parado. Sin cámara, o si se pierde, cuenta lo que marca la cinta. No la para.
- **La silla:** la cámara del escritorio se enciende al dejar de tocar el PC 4 segundos y mira una vez por segundo si hay
  alguien (también a oscuras). Si lo hay, InstantHMR en la CPU dice si está sentado o de pie, por los muslos: de pie junto a la
  mesa es como si la silla estuviera vacía. Al abrir su imagen en Ajustes, el esqueleto sale de los modelos de la gráfica. Con la silla vacía 2 minutos, se ha levantado, aunque se toque el PC desde la
  cama; viéndole ahí, sigue sentado aunque no toque nada (`Chair` en `core/src/sitting.rs`).
- **Los ejercicios (los 28, `core/src/coach.rs`, desde el 2026-12-16):** cuenta las repeticiones bien hechas o para el
  reloj si se deja la postura (planchas, pared, rodillas arriba, escalador, boxeo), y dice los fallos en voz alta: unos 35
  distintos (bajar más, la cadera hundida o alta, las rodillas hacia dentro, los talones despegados, la rodilla que pasa del
  pie, el tronco echado, sin subir del todo, demasiado deprisa, brazo y pierna del mismo lado…). Lo de cada repetición se
  juzga entero al acabarla, para no corregir por un instante raro. Con cámara solo cuenta lo que ve: si no ve a nadie,
  espera. Por tiempo, si se pide o si se pierde el móvil.
- **Con la cámara girada o alta** (2026-12-19): un ángulo en la imagen engaña, así que se compara con algo que la perspectiva cambia igual.
  En las flexiones en el suelo, lo que baja el hombro sobre la mano, contra el brazo estirado; en brazo y pierna contrarios, el pie
  contra la línea de la espalda. `node ui/test/entrenador.ts flexion muchas` los prueba desde diez sitios.
- **Cómo se ha afinado:** `node ui/test/entrenador.ts` filma a los muñecos con una cámara imaginaria (`ui/test/filma.ts`:
  los 33 puntos de MediaPipe, con ruido, desde cinco sitios y cuatro alturas), haciendo cada ejercicio bien y con cada fallo,
  y lo pasa por el entrenador de verdad. Bien hecho, tiene que contar todas y no quejarse desde ningún sitio; mal hecho,
  decirlo desde la mayoría. 105 casos y 452 tomas, todos bien.
- **En la sesión** sale en pequeño lo que ve la cámara, con el esqueleto, y se puede ocultar.

Falta:
- Grabar otra vez el escalón, la encimera, la patada atrás y los talones, que salieron mal. Los 28 se grabaron con una persona el 2026-12-20. Los puntos se pasan con `cargo run -p kfitness-core --example repeticiones`,
  o con `solidas` los de 3D. «Grabar todos», en Ejercicio → Ejercicios (escondido: `GRABAR` en `Entrenar.tsx`), guía una serie corta de cada uno, por tiempo y sin apuntar
  nada, y deja los puntos de los dos modelos en `grabaciones` de la carpeta de datos (una línea por imagen, sin la imagen).
- Repartir los puntos a BodyLink por el enlace, con el nombre, el sitio y la vista de cada cámara. Si se anda en la cinta ya
  lo manda (`steps`, `docs/enlace.md`).

### 11. Móviles como cámaras: K-Cámara

App de Android en `camara/` (Kotlin, CameraX), porque una página web no puede despertarse sola.

- **En reposo,** pantalla y cámara apagadas, a la escucha. El PC la enciende (1-3 s) y la apaga al terminar; si la conexión
  se queda colgada, la apaga ella en unos 20 segundos. Funciona con el móvil bloqueado.
- **Dos versiones:** la completa (Android 10, 64 bits), que también sabe calcular la postura y mandar solo los puntos por UDP
  (para BodyLink), y la ligera (desde Android 6, también de 32 bits, 4 MB), que solo manda la imagen.
- **Instalar:** Ajustes → Cámaras → «Instalar en un móvil» da un código QR, y K-Fitness da a cada aparato la suya. Ofrece
  actualizar solo cuando hace falta (`ENOUGH` en `cameras.rs`), porque hay que aceptarlo en el móvil. En un Xiaomi hay que
  activar el inicio automático; `camara/aligerar.ps1` lo deja solo para hacer de cámara.
- **El enfoque:** al abrirse la cámara enfoca al centro y se queda fija (desde la 0.8): sola, la del Cubot a veces se queda borrosa.
- **Al reiniciar el móvil,** vuelve sola hasta Android 10; desde el 11 hay que abrirla una vez.
- **Sacar versión:** subir `versionCode`, `gradlew assembleRelease` en `camara/` y `npm run tauri build`, que deja las dos
  junto al ejecutable. Van firmadas con la clave de pruebas de este PC: con otra habría que desinstalar y volver a instalar.
- **Medido** a 640×480, del móvil al PC, bloqueado: POCO F2 Pro, 115 ms a 30 por segundo; Redmi Note 8 Pro, 126 ms a 30 y 184
  a 15 (lo que usa K-Fitness). Calculando el POCO y con la pantalla encendida, 50 ms a 60, para jugar. La imagen son
  0,8 MB/s. Corriente del POCO: 99 mA en espera, 563 mandando la imagen y 722 calculando él.
- **Para medir:** `camara/medir.py` (puntos), `camara/pc.py` (imagen) y `camara/gasto.py` (batería).
- **Riesgo:** la batería de un móvil siempre enchufado. Mejor no tenerla todo el día al 100 %, y mirar que no se hinche.

### 12. Voz durante el ejercicio: Libra TTS

- Explica el ejercicio al empezar, cuenta, avisa de lo que falta, corrige la postura si la cámara ve algo mal, anima y
  lleva los descansos.
- Las frases se graban por adelantado con Libra, pidiendo turno en GPU Swap, y se guardan como audio. Al entrenar solo
  se reproducen: suenan al momento, no ocupan la gráfica y funcionan aunque haya un juego o un modelo cargado.
- Muchas variantes de cada frase, sin repetir las recientes, para que no canse: unas 770 por voz desde el 2026-12-16. Cada
  ejercicio tiene su presentación, sus consejos (se dicen al empezar la serie) y sus propias correcciones, además de las
  generales (`camara-baja:sentadilla` y `camara-baja` se mezclan). También: qué serie es («Vamos con la tercera»), el
  ejercicio que viene en el descanso, lo que queda de sesión, los segundos que quedan en las largas, «Ahora sí» al corregir
  un fallo y «Te están saliendo perfectas» tras varias seguidas bien. En la cinta: los kilómetros, la mitad, los minutos que
  quedan y, de vez en cuando, un ánimo o un consejo de postura. Y por la ruta (`porRuta`): adónde se va y cuánto falta al
  empezar y a 10, 5, 3, 2 y 1 km, 500 y 200 m; la llegada a cada sitio y cuál viene. Los nombres van en `ui/src/voz-lugares.json`
  (plantillas y cómo se dicen los raros); sin grabar aún, dice lo mismo sin el nombre.
- Habla poco: los números y lo importante. Una corrección tiene prioridad sobre un ánimo.
- Baja el volumen de la música o del vídeo mientras habla.
- Ajustes: cuánto anima (nada, normal, mucho) y si cuenta en voz alta. Lo que dice sale también escrito.

### 13. Diseño

Maqueta en `docs/maqueta.html` (el muñeco de ahí es el primero, plano). No debe parecer una plantilla genérica.

- **Idea:** cada pantalla es un mosaico de bloques, con uno lleno de color para lo principal, números grandes y un color
  por disciplina (fuerza, cardio, comida y peso). Está en `ui/src/bloques.css`. El muñeco animado sale en todas partes.
- **Temas (hecho):** en Ajustes, y cada dispositivo recuerda el suyo. Piscina (azul oscuro y turquesa, por defecto) y
  Pabellón (verde petróleo y amarillo); el Claro se quitó el 2026-12-17, a petición suya. Cambian colores, formas y tamaños, no la disposición. Están en
  `ui/src/temas.ts` y `ui/src/temas.css`. La sesión va en grande en todos, porque se mira de lejos.
- **Ejercicio → Mi plan (hecho, 2026-12-15):** lo de hoy en bloques llenos de color (Caminar y Tabla, que antes se
  llamaban «Cinta» y «Fuerza»; los identificadores internos siguen siendo `cinta` y `fuerza`). Debajo, «Hacer otra cosa»:
  Caminar, Correr, Bici y Tabla como iguales, cada una con la última vez y su panel (cinta guiada, apuntar a mano, sesiones).
  La Ruta tiene globos en las paradas y pueblos (altura, lo que falta y lo que se sube) y un perfil del terreno.
- **Enlace con BodyLink (preparado, 2026-12-15):** K-Fitness guarda la única conexión con la cinta y reparte sus datos
  a otros programas del PC por `127.0.0.1:7111` (líneas de JSON). Aceptan velocidad e inclinación con la cinta en marcha,
  arrancarla (solo quien está encima, con el mando; las sesiones de K-Fitness, nunca) y parar. Protocolo en `docs/enlace.md`. Pendiente: la bici (ESP32) y los puntos de las cámaras por el mismo enlace.
- **Menú:** Hoy; Ejercicio (Mi plan, Hoy, Ejercicios, Historial); Comida (Hoy, Mañana, Semana, Recetas, Cesta, En casa); Salud (Resumen, Peso,
  Tensión, Cintura, Informe); Ruta (Mapa); Progreso (Estadísticas, Logros, Juntos, Tienda), y el coach y los ajustes en sus iconos. En el móvil, fijo abajo, con las partes de cada sección como pestañas arriba.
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
- **Muñeco:** un cuerpo en 3D con esqueleto, ropa y zapatillas de los colores del tema, y los músculos que trabajan
  dibujados encima, más encendidos cuanto más se esfuerzan. La cara es sencilla: parpadea y hace gesto de esfuerzo cuando
  toca. Cada ejercicio se define con unas pocas posturas y el resto se
  calcula (rodillas, codos, hombros, dedos y el pie que rueda de talón a puntera), así que añadir uno no exige dibujarlo ni
  descargar vídeos. Hecho (2026-12-16), en `ui/src/figura/`:
  - `movimientos.ts`, `estirar.ts` y `andares.ts`, las posturas (`piezas.ts`, las que se repiten; `<id>~`, el otro lado de un estiramiento); `esqueleto.ts`, lo que se calcula; `objetos.ts`, la cinta, la bici, la
    silla…; `musculos.ts` y `colores.ts`; `pinta.ts` y `sombreadores.ts`, el dibujo (WebGL, todos en un solo lienzo).
  - En la cinta anda o corre a la velocidad y con la cuesta de verdad, y espera de pie si está parada.
  - El cuerpo sale de `scripts/cuerpo.py`, a partir de la malla libre de MakeHuman.
  - Los que no acaban como empiezan llevan `corte`: se desvanecen al final y vuelven a salir desde el principio (`despertar`).
  - Para retocarlo: `npm --prefix ui run dev` y `http://localhost:1421/munecos.html` (opciones, al principio de `hoja.ts`;
    `lupa=manoD` enseña las manos de cerca). `node ui/test/figura.test.ts ver` mide pies hundidos, brazos que se meten en el
    cuerpo y tirones; `npm --prefix ui test` no deja pasar ninguno. `node ui/test/choques.ts est_` mide con la malla qué parte se mete en
    otra, cuántos milímetros y cuándo, y a qué alto quedan las manos y los pies del suelo; es prueba en todos los ejercicios y estiramientos. Al subir un brazo, la piel de la axila se recoge (`axila` en `pinta.ts`).

### 14. Mediciones: peso y tensión

El programa dice cuándo medirse, siempre a la misma hora y en las mismas condiciones, para que los datos se puedan
comparar.

- **Rutina de la mañana:** levantarse, ir al baño, pesarse y, si toca, medirse la cintura; después, sentarse 5 minutos y
  tomarse la tensión. Antes de desayunar, del café y del ejercicio.
- **Peso:** cada mañana, con poca ropa o siempre la misma.
- **Tensión:** dos mañanas a la semana (de lunes a domingo, con al menos dos días en medio), con dos tomas separadas por
  un minuto. Hasta el 2026-12-24, la primera semana era mañana y noche, que es la pauta para saber si alguien la tiene alta.
  - Sentado, con la espalda apoyada, los pies en el suelo, el brazo a la altura del corazón y sin hablar.
  - Se guardan la alta, la baja y el pulso. Cuenta la media de las dos últimas semanas (sin el primer día de todos), no un
    valor suelto.
  - Las tomas seguidas (a menos de 15 minutos una de otra) se enseñan como una, con su media: un punto en la gráfica y
    una línea en la lista, con las tomas debajo. Borrarla borra todas.
  - Media de 135/85 o más en casa: recomendar consultarlo con el médico.
  - 180/110 o más en reposo: ese día no se propone ejercicio. Repetir la toma y, si sigue así, consultarlo.
- Si se salta una medición, no pasa nada: se espera a la siguiente, sin recuperarla a deshora.
- El aviso sale en el PC a partir de las 10:30, una vez, y dice lo que toca. «Vamos» abre la guía y va llevando de una cosa a
  otra (`ui/src/toca.ts`): el peso (si ese día aún no), la cintura una vez a la semana y la tensión. Pasa sola a la siguiente,
  y cada una se puede saltar. De pie (peso y cintura) y sentado (tensión) se guardan por separado: la X de una no quita la otra.
- Las ventanitas de aviso crecen si el texto no cabe (2026-12-26): la página mide y pide el alto (`useAlto` en `Aviso.tsx`,
  `fit_alert`). Para verlas sin esperar: `K-Fitness.exe --oculto --aviso=N` (0 a 6; 6, el último logro).
- El tensiómetro no tiene Bluetooth: se apuntan los números a mano.
- Guía ilustrada paso a paso, con el muñeco: postura, manguito, esperas con cuenta atrás y báscula.
  - La X la cancela y quita lo apuntado en ella, también al final. Al acabar, «otra vez» lo quita y repite; «Hecho» lo deja.

### 15. Despertador con el PC (hecho)

- La Raspberry (`rpi/despertador.py`) solo enciende el PC, 2 minutos antes (y otra vez a falta de 1). Aprende la hora de K-Fitness mientras el
  PC está encendido.
- El día empieza a las 5:00 en todo el programa (plan, racha, comida, pasos, tensión, coach; `walk::day_of`, y `logica`
  en la interfaz): lo de la madrugada cuenta para el día anterior.
- K-Fitness decide, una vez al día (`alarm::Alarm::action`):
  - Recién encendido por la Raspberry (sin tocar nada, hasta 10 minutos antes de la hora): suena en cuanto arranca.
  - A su hora, si nadie ha tocado el PC en la media hora de antes (encendido desde ayer): música que sube poco a poco. Si se ha usado en esa media hora, no suena: buenos días con el resumen.
  - Usándolo en la media hora antes de la hora, tras haber dormido: buenos días y ya no suena.
  - Sin despertador ese día o pasada su hora: PC recién encendido, buenos días enseguida; si ya estaba encendido, cuando
    se use tras haber dormido (3 horas o más sin tocarlo desde las 5:00). Despierto toda la noche, no hay buenos días.
  - Los buenos días abren la ventana directamente en el resumen del día.
    Dice lo mismo que Hoy y que la semana de Mi plan: el cardio de cada día (caminar, correr o bici) sale de `agenda::week`,
    no de `plan::week`.
  - Reinicio: el día ya ha empezado y no se repite.
- Hora, días, saltar mañana, volumen, música y 10 minutos más. Se calla solo a los 30 minutos.
- Música: una lista de carpetas y canciones sueltas, que se eligen con un explorador de las carpetas del PC (también desde
  el móvil). Sale una al azar entre todas sus canciones, todas con las mismas posibilidades; mientras suena no repite,
  y otro día puede volver a salir la misma. Sin música, un tono suave.
- Arranca con Windows, sin ventana, en el icono de la bandeja (`--oculto`); al activar el despertador se pone solo. La
  opción está en Ajustes → Avisos y horario, solo en la ventana del PC. Al arrancar, el programa apunta el inicio de
  Windows a sí mismo, esté donde esté; una copia de pruebas (`KFITNESS_DATA`) no lo toca.
- Mientras suena, el muñeco duerme en su cama, se incorpora apartando la manta, se sienta en el borde, se levanta y se
  estira (`despertar` en `movimientos.ts`; la cama y la manta, en `objetos.ts`).
- Al sonar pone el volumen de Windows elegido y quita el silencio; al pararlo, lo deja como estaba.
- **Estoy de viaje** (Ajustes → Avisos y horario; `core/src/trip.rs`), con día de salida y, si se sabe, de vuelta:
  - Mientras dura, sale arriba en Hoy, con la fecha de vuelta y «Ya he vuelto» (pregunta antes). También desde la web.
  - Desde el día siguiente al de salida, ni suena ni se enciende el PC. La Raspberry guarda las fechas.
  - La racha se congela (también la semanal de Estadísticas): lo hecho suma, lo no hecho ni rompe ni quita puntos. Sin avisos
    de ejercicio ni de medirse.
  - Desde ese mismo día, usar el ratón o el teclado con las manos 5 minutos distintos en 10, la cinta o la báscula termina el
    viaje. El control remoto no cuenta: su entrada es simulada y Windows la da sin aparato de origen (`devices/src/hands.rs`).
    Para verlo en directo: `cargo run -p kfitness-devices --example manos`.
  - Solo vale con un día entero fuera entre la salida y la vuelta; si no, sus días cuentan como cualquier otro (para que no
    sirva de excusa, decisión del usuario, 2026-12-19). No se puede declarar un viaje ya pasado.
- Dejar la alarma del móvil como respaldo.
- Falta: el resumen con la voz de Libra.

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
  - En su tarjeta, las calorías quemadas hoy con el ejercicio y una barra hasta las que se queman haciendo lo que toca
    (`agenda::burned`; se calcula una vez al día), con lo que falta o lo que se pasa. Sin meta en descanso, de viaje o con malestar.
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
- **Rutas:** los kilómetros de la cinta avanzan por un recorrido real (Alpujarra, Camino de Santiago), con mapa y GPX. Mapa en `ui/src/Mapa.tsx`, con el relieve del IGN de fondo (`scripts/relieve_mapa.py <ruta>`; de momento, La Alpujarra).
- **Hecho (2026-12-24): el recorrido en 3D.** Botón «3D» del mapa, con las cuatro vistas y en cualquier ruta, también las propias y
  las de fuera de España. Motor propio en WebGL2, sin librerías y sin conexión: las mismas teselas de los mapas puestas sobre las
  alturas del terreno, el camino encima y la cara de cada uno sobre su sitio (sin muñeco: lo quitó el usuario). Va enlazado con «El
  terreno», como el mapa plano. Y pantalla completa.
  - El botón de reproducir vuelve a ver lo andado entre todos (decisión del usuario): salen todos del principio, cada uno avanza los
    días que anduvo, también en «El terreno», y acaba donde va cada uno, no en el destino. La cámara sigue al que va delante y a los
    que lleva a menos de 5 km, y al final se ve a todos. Los días salen de `share::past`: los míos, de mis paseos; los de los demás,
    de los km por día de su tarjeta, que no dice en qué ruta, así que se cuentan hacia atrás desde el último. En una ruta en la que
    nadie ha andado, la recorre entera.
    Mientras avanza se puede mover, acercar, girar y tumbar la cámara (lo pidió el usuario): sigue al que quede más cerca de lo que se
    señala (en la duda, a uno mismo), o a quien se toque en el mapa o en la lista, y al final se queda como se dejó. El botón de la
    gente la devuelve a la automática.
  - `ui/src/Mapa3D.tsx`, la vista (cámaras, gestos, vuelo y lo que va encima); `ui/src/mapa3d/`: `motor.ts` (qué teselas y con cuánto
    detalle), `sombreadores.ts`, `alturas.ts` y `cuentas.ts` (las cuentas, con pruebas en `ui/test/mapa3d.test.ts`).
  - Alturas: `bin/mapas/alturas.mbtiles`, unos 20 MB para todas las rutas, en `/mapa/alturas/z/x/y`. Las baja el programa solo
    (`app/src/ground.rs`; el formato, en `core/src/terrain.rs`) en las rutas que ya tienen sus mapas: IGN a 25 m, y Copernicus donde
    el IGN no llega. Mientras faltan, el botón dice por dónde va.
- **Caminar juntos** (hecho y en uso con Weight Tracker desde el 2026-12-16): sección «Ruta» del menú, con «Mapa» y «Tu gente» (todo lo que comparte cada uno al lado de lo mío); misma ruta, ánimos y un interruptor para cada
  cosa que se comparte. Formato en `docs/CAMINAR-JUNTOS.md`. Peso y tensión incluidos, sin cifrar.
- **Hecho (2026-12-16): cerrar el día** (`core/src/protein.rs`). En Comida → Hoy, la proteína que llevas, la que traerán las comidas que quedan y, desde las 17:00, tres ideas sin cocinar (primero lo que hay en casa, nunca lo que no gusta); en Hoy, una línea si falta. Lo comido guarda su proteína desde ese día (`eaten.protein`). Desde el mismo día, también la fibra del día con su barra, y en Hoy y Comida → Hoy una línea «Proteína X de Y g · Fibra X de 25 g» bajo las calorías.
- **Hecho (2026-12-16): previsión del peso** (`core/src/forecast.rs`, Salud → Peso): ritmo por la recta de 4 semanas, dónde estarás en 4, cuándo llegarías al peso objetivo (opcional, Ajustes → Perfil), aviso de estancamiento (3 semanas) y de bajar demasiado deprisa (más del 1 % a la semana). También va al coach.
  Las 6 primeras semanas desde la primera pesada no avisa de bajar deprisa: lo que se pierde al principio es sobre todo agua, y lo dice (2026-12-21).
- **Hecho (2026-12-16): resumen de los lunes** (`app/src/weekly.rs`, `ui/src/ResumenSemana.tsx`): arriba en Hoy, la semana pasada al lado de la anterior (ejercicio, km y ruta, tabla, peso medio, tensión, silla, comida apuntada, logros), lo mejor y qué mejorar; hasta «Entendido» (texto `weekly-seen:<perfil>`, en todos los aparatos). También va al coach.
- **Hecho (2026-12-16): informe para el médico** (Salud → Informe, `app/src/report.rs`, `ui/src/Informe.tsx`): asistente (periodo, qué incluir, notas) y hoja de papel. «Guardar en PDF» la hace el PC sin diálogo de imprimir (`app/src/pdf.rs`: ventana oculta `informe-pdf` + `PrintToPdf` de WebView2, A4, sin cabecera ni pie): en la ventana se elige dónde; en la web se descarga de `/informe.pdf?s=`. «Imprimir» sigue al lado.
- **Logros de peso** (2026-12-16, a petición suya): kilos menos por la media de una semana (al menos 3 días con pesada), IMC por debajo de 30/25 y cintura; solo los que vienen al caso, y no se comparten.
- **Logros:** los propios, hechos, y el duelo de la semana y el camino de la familia de Weight Tracker. Faltan los demás comunes.
- **Hecho (2026-12-16): cintura** (`core/src/waist.rs`). Salud → Cintura y tercera tarjeta en Resumen; guía con el muñeco (ombligo,
  recta alrededor, de pie). Una mañana a la semana: entra en el aviso de medirse y, si toca, se encadena tras pesarse. Cintura
  entre altura (menos de 0,5) y los límites de la OMS por sexo. No se comparte ni da logros.
- **Hecho (2026-12-16): coach** (`app/src/chat.rs`, `ui/src/Coach.tsx`, icono de robot junto a Ajustes, sin preguntas
  hechas). Charla con el modelo del PC (Ajustes → IA: Llama-Swap u Ollama, modelo, turno de GPU Swap; Qwen4 por defecto) con un resumen de los datos ya calculado: perfil, peso, cintura, tensión, hoy,
  plan, ejercicio de 14 días, totales, silla, comida (hoy, 7 días, mañana), gustos, despensa y logros. Solo aconseja.
  Desde una receta, «Preguntar al coach» (2026-12-20): con cada pregunta va esa comida entera (`chat::dish`: ingredientes,
  pasos, lo que falta) y, si en su lugar va otra cosa, se le dice que es eso lo que se come.
  También desde Comida → Recetas (2026-12-26), esté o no en el menú (`chat::listed`).
- **Hecho (2026-12-24): registro de fallos** (`app/src/log.rs`): `kfitness.log`, en la carpeta de los datos; al pasar de 1 MB
  empieza otro y queda el anterior. Lo mismo no se repite en una hora. Un fallo interno queda apuntado con su sitio y no para lo
  que está siempre en marcha (avisos, despertador, cinta, cámaras). Si falla una pantalla (`ui/src/Fallo.tsx`), lo dice en su
  sitio, las demás siguen y queda apuntado también.
- **Hecho (2026-12-16): exportar e importar** (Ajustes → Tus datos, `app/src/backup.rs`). Exportar: la base de datos entera
  (`.db`), con el diálogo de Windows para elegir dónde (o descargada en la web, `/datos/exportar`). Importar: solo en la ventana del PC, eligiendo la copia con el diálogo de Windows; guarda
  antes `kfitness-antes-importar-<fecha>.db` y reinicia el programa.

### Extras

- Ver el recorrido mientras se anda: la vista en 3D de Ruta, avanzando sola con la cinta, o Street View (saltos de unos 10 m entre
  fotos; mirar antes los límites y el precio de la API).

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
- Ejercicios de tirar (espalda y bíceps): faltan en el plan porque piden material. Se añaden cuando haya mancuernas o una goma
  elástica, con su muñeco, su voz, las reglas de la cámara y su sitio en las listas de lesiones.
- Si el tensiómetro es de brazo o de muñeca.

Es una ayuda para entrenar y comer mejor, no sustituye a un médico.
