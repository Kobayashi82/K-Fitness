# K-Fitness. Plan del programa

Creado: 2026-12-12 · Reescrito: 2026-12-13 · Estado: empezado el núcleo (`core` y `devices`), todavía sin ventana.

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
- Caminar: meta de 1 hora al día, repartida en ratos (por ejemplo, 3 de 20 minutos, que también cortan las horas sentado).
  Se llega poco a poco, empezando por 20-30 minutos.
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

### 7. Pulso: pulsera Xiaomi o banda de pecho (opcional)

- Candidata: Xiaomi Smart Band 11. Emite el pulso por Bluetooth y debería poder leerse desde el PC con el servicio
  estándar de pulso. Hay que activarlo a mano en la pulsera, y falta probarlo.
- Los pasos y el sueño no salen por ahí: se quedan en la app de Xiaomi. Para traerlos haría falta otra vía, sin decidir.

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
- Recetas según lo que quede del día y lo que haya en casa, menú semanal y lista de la compra.
- Para apuntar lo que se come:
  - Código de barras con el móvil, en Open Food Facts.
  - Texto libre («dos huevos y una tostada»): Qwen4 lo interpreta y las calorías salen de la base de datos de alimentos.
  - Comidas y recetas guardadas, para repetirlas con un toque.
- Qwen4 puede proponer recetas, pero no decide calorías ni cargas.
- Pendiente: la base de datos de alimentos frescos. BEDCA es la española; hay que mirar sus condiciones de uso.

### 9. Avisos y descansos

- **Levantarse:** cuenta el tiempo seguido usando el PC por la actividad de teclado, ratón y mando. A los 50 minutos
  (ajustable) avisa y propone algo de 2 a 5 minutos: andar, estirar o unas pocas sentadillas.
- **Ejercicio del día:** avisa a las horas elegidas de lo que toca, y otra vez si se deja para luego.
- Si ya te has levantado o has usado la cinta, la cuenta vuelve a cero y no avisa.
- Tres niveles: primero una notificación pequeña; si se ignora, una tarjeta más grande; después, una ventana en el centro.
  Siempre se puede posponer, y queda apuntado cuántas veces.
- Con un juego o un vídeo a pantalla completa, o en una llamada, no interrumpe de golpe: espera un poco, con un límite.
- Horas de silencio y pausa de un día.
- Lo que se hace en los descansos cuenta en el historial, junto a las horas sentado y el rato más largo sin levantarse.

**Bloqueo del PC (aplazado).** La idea era una pantalla propia encima de todo, con YouTube, Jellyfin y la música
permitidos y una salida de emergencia que quedase a la vista. Se retomará solo si los avisos no bastan.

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

- **Idea:** el suelo de un pabellón deportivo. Fondo verde petróleo, líneas pintadas y un color por disciplina: naranja
  para fuerza, amarillo para cardio, verde para comida y azul claro para peso. Sin tarjetas.
- **Hoy:** una pista de atletismo que se va pintando; dentro, el ejercicio que toca, animado.
- **Semana:** siete calles, una por día.
- **Comer:** las recetas como platos, con sus proporciones.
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
- El aviso de la mañana tiene que llegar al móvil, porque a esa hora aún no se está en el PC. Falta decidir cómo.
- Tensiómetro: si tiene Bluetooth, se intenta leer solo; si no, se apuntan los números a mano.

### Extras

- Ver un recorrido mientras se anda: Street View (saltos de unos 10 m entre fotos) o el mapa 3D fotorrealista de
  Google, más fluido. Con la altura de la ruta, la cinta podría subir la inclinación sola. Mirar antes los límites y
  el precio de la API.

## Orden

Pruebas previas, en pequeño, porque son las que podrían cambiar el diseño:

- Bluetooth de la cinta: encenderla con la app de MERACH cerrada y escanear desde el PC.
- Postura en la CPU desde Rust.

Fases:

1. Avisos para levantarse, perfiles, asistente, historial y báscula.
2. Cinta, y bicicleta a mano.
3. Pruebas físicas, plan semanal y sesión guiada, con animaciones y voz.
4. Dieta.
5. Cámaras y detección de ejercicios, con las correcciones por voz.
6. Extras, y el bloqueo si al final hace falta.

## Pendiente de decidir o comprobar

- Si la cinta tiene Bluetooth y si habla FTMS.
- Qué móvil o móviles se usan como cámara: marca, modelo y versión de Android.
- Dónde se guarda la cinta.
- De dónde salen los datos de alimentos frescos.
- Si se compra la pulsera.
- Marca y modelo del tensiómetro, y si tiene Bluetooth.
- Cómo llega al móvil el aviso de la mañana.

Es una ayuda para entrenar y comer mejor, no sustituye a un médico.
