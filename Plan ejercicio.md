# K-Fitness. Plan del programa

Creado: 2026-12-12 · Reescrito: 2026-12-13 · Estado: solo planificación, no hay nada programado.

## Objetivo

Bajar de peso y hacer más ejercicio. Un programa en el PC que prepare el plan de cada persona, compruebe que se cumple,
lleve el historial de todo y bloquee el PC hasta que lo del día esté hecho.

## Tecnología

**Tauri 2 (Rust y React) con un servidor web dentro.** Un solo programa que arranca con Windows y se queda en la
bandeja. La misma interfaz sirve en la ventana del PC y en el navegador del móvil.

- Una web sola no vale: no puede bloquear el PC ni registrar la cinta con todo cerrado.
- K-Scale ya está hecho así: se aprovechan el Bluetooth, las fórmulas, los perfiles y las pantallas.
- La alternativa era C# (lo de K-Desktop). Solo se cambiaría si falla la prueba del bloqueo.

### Organización

```
K-Fitness/
  core/      perfiles, plan, historial, dieta y reglas (sin interfaz)
  devices/   Bluetooth: cinta, báscula y banda de pulso
  vision/    postura y conteo de repeticiones
  server/    web para el móvil y entrada de vídeo
  app/       Tauri: ventanas, bandeja y bloqueo
  ui/        React, para el PC y el móvil
  android/   app de la cámara, en Kotlin
  docs/      protocolos y notas
```

- Una sola base de datos SQLite, en el PC y fuera del repo. Se importa lo que haya en K-Scale.
- Todo pasa por `core`: la cinta, la cámara y la báscula solo avisan de lo que ha ocurrido, y `core` decide si el día
  está cumplido.

## Piezas

### 1. Perfiles y asistente

- Varios perfiles, cada uno con su plan, su historial y su dieta.
- El asistente pregunta edad, sexo, altura, peso, objetivo, experiencia, lesiones, material, días y tiempo disponibles.
- Preguntas de salud previas. Si alguna respuesta lo aconseja, recomienda consultar a un médico antes de empezar.
- Pruebas físicas iniciales, sin llegar al límite: caminar a ritmo fijo en la cinta, sentadillas, flexiones y plancha.
  Dan el punto de partida y se repiten cada 4 semanas para ajustar el plan y ver el progreso.

### 2. Plan de ejercicio

- Por semanas: qué toca cada día, de qué tipo (fuerza, cardio) y cuándo se descansa.
- Subidas graduales y semanas más suaves. Se ajusta a lo que se va cumpliendo y a lo que ha costado cada sesión.
- Referencia de la OMS para adultos: 150-300 minutos semanales de actividad moderada y fuerza 2 días o más. Se llega
  poco a poco.
- Lo deciden reglas fijas, no una IA, para que sea previsible y se pueda comprobar.
- Día de enfermo o de lesión: el plan se adapta y el bloqueo no obliga a entrenar.
- Catálogo de ejercicios a partir de free-exercise-db (más de 800, con imágenes, licencia Unlicense). Hay que traducir
  los que se usen.

### 3. Historial

- Peso y composición corporal.
- Sesiones de ejercicios, con sus series y repeticiones.
- Cinta, separando caminar y correr por la velocidad (por ejemplo, correr a partir de unos 7 km/h).
- Bicicleta estática.
- Comidas y calorías.
- Lo que se haga fuera del plan también cuenta.

### 4. Báscula

- K-Scale pasa a ser parte de K-Fitness y en el futuro se elimina como programa aparte. No se toca hasta que su parte
  funcione aquí.
- Protocolo Bluetooth y fórmulas ya resueltos, comprobados con la app oficial.

### 5. Cinta: MERACH T12 (plegable, inclinación del 15 %, probablemente el modelo T12B2)

- Velocidad, inclinación, distancia y tiempo por Bluetooth, si lo tiene.
  - MERACH dice que funciona con su app, con Kinomap y con Zwift, lo que apunta al estándar **FTMS**. No está confirmado.
  - Si es FTMS, quizá también acepte órdenes, como cambiar la inclinación.
  - Si usa un protocolo propio, se descifra como se hizo con la báscula.
- Pendiente: dónde guardarla cuando no se usa, porque no cabe debajo de la cama. Mejor si se puede quedar montada
  delante de una pantalla.

### 6. Bicicleta estática

- No tiene Bluetooth: la resistencia y los metros se ponen a mano.
- La cámara puede comprobar que se está pedaleando y contar las pedaladas y el tiempo.

### 7. Banda de pulso Bluetooth (opcional)

- Mediría el esfuerzo igual en cinta, bici y ejercicios, y mejoraría las pruebas y el cálculo de calorías.

### 8. Dieta

- Calorías y proteína de cada día según el perfil y el objetivo, con límites para que el déficit no sea excesivo.
- Se corrigen cada semana con la tendencia real del peso, en vez de fiarse de las calorías que dan las máquinas.
- Recetas según lo que quede del día, menú semanal y lista de la compra.
- Para apuntar lo que se come:
  - Código de barras con el móvil, en Open Food Facts.
  - Texto libre («dos huevos y una tostada»): Qwen4 lo interpreta y las calorías salen de la base de datos de alimentos.
  - Comidas y recetas guardadas, para repetirlas con un toque.
- Qwen4 puede proponer recetas, pero no decide calorías ni cargas.
- Pendiente: la base de datos de alimentos frescos. BEDCA es la española; hay que mirar sus condiciones de uso.

### 9. Bloqueo del PC

- Pantalla propia a pantalla completa y siempre delante, no el bloqueo de Windows. Debajo siguen funcionando todos los
  servicios (Claude, Radio Slop, GPU Swap, Jellyfin, Anyone…).
- Muestra lo que falta del día, por ejemplo «te quedan 20 sentadillas».
- Con el PC bloqueado se puede usar YouTube, Jellyfin y la música, para ver o escuchar algo mientras se anda.
- Salida de emergencia: existe, pero cada uso queda registrado a la vista en la app, para que no tiente usarla.
- Ctrl+Alt+Supr no se puede bloquear.
- Pendiente: cuándo bloquea (al encender, a una hora fija o cada cierto tiempo).

### 10. Cámaras y detección de ejercicios

- Detección de postura en el PC, en la CPU, sin usar la gráfica: no compite con los modelos ni con los juegos.
  - Candidato: RTMPose con ONNX Runtime. Su artículo da más de 90 FPS en un i7-11700, y hacen falta 10 o 15. Falta
    probarlo desde Rust. Alternativa: MediaPipe dentro de la interfaz.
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
  - Al enviar: 640×480 a 10 o 15 fotogramas por segundo, comprimido con el chip del propio móvil.
- Para añadir una cámara: código QR en el programa del PC y escanearlo con el móvil.
- Riesgo: Android limita encender la cámara en segundo plano. Hay que probarlo en el móvil concreto. En Xiaomi hay que
  configurar el inicio automático y quitar el ahorro de batería.

### Extras

- Ver un recorrido mientras se anda: Street View (saltos de unos 10 m entre fotos) o el mapa 3D fotorrealista de
  Google, más fluido. Con la altura de la ruta, la cinta podría subir la inclinación sola. Mirar antes los límites y
  el precio de la API.
- Que Echo cuente las repeticiones en voz alta o anime.

## Orden

Pruebas previas, en pequeño, porque son las que podrían cambiar el diseño:

- Bluetooth de la cinta: encenderla con la app de MERACH cerrada y escanear desde el PC.
- Bloqueo: Alt+Tab, tecla Windows, varios monitores, y YouTube y Jellyfin dentro.
- Postura en la CPU desde Rust.

Fases:

1. Perfiles, asistente, historial y báscula.
2. Cinta, y bicicleta a mano.
3. Pruebas físicas y plan semanal.
4. Bloqueo.
5. Dieta.
6. Cámaras y detección de ejercicios.
7. Extras.

## Pendiente de decidir o comprobar

- Si la cinta tiene Bluetooth y si habla FTMS.
- Qué móvil o móviles se usan como cámara: marca, modelo y versión de Android.
- Dónde se guarda la cinta.
- Cuándo bloquea el PC, y a qué perfiles se aplica.
- De dónde salen los datos de alimentos frescos.
- Si se compra la banda de pulso.

Es una ayuda para entrenar y comer mejor, no sustituye a un médico.
