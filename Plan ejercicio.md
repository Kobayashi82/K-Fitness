# K-Fitness. Plan: programa de ejercicio, cinta, báscula y alimentación

Fecha: 2026-12-12 · Estado: solo planificación, no hay nada hecho.

## Objetivo

Bajar de peso y hacer más ejercicio. Un programa en el PC que lleve el plan de cada día, compruebe que se cumple y bloquee el PC hasta que esté hecho.

## Piezas

### 1. Programa del PC (el centro)

- Tablas de ejercicios por día, que vayan variando, con días de descanso y que se ajusten a lo que se va cumpliendo.
- Historial de todo: ejercicios, cinta, peso, comidas.
- Desde aquí se gestionan las cámaras, la cinta y la báscula.

### 2. Cinta de correr: MERACH T12 (plegable, inclinación del 15 %, probablemente el modelo T12B2)

- Cuenta como ejercicio del plan, por ejemplo minutos o kilómetros.
- Si se usa cuando no toca, también se registra y el programa lo tiene en cuenta.
- Lectura de velocidad, inclinación, distancia y tiempo por Bluetooth, si lo tiene.
  - MERACH dice que funciona con su app, con Kinomap y con Zwift, lo que apunta al estándar **FTMS**. No está confirmado.
  - Si es FTMS, también se le pueden enviar órdenes, como cambiar la inclinación.
  - Si usa un protocolo propio, se descifra como se hizo con la báscula de K-Scale.
- Andar o correr se distingue por la velocidad (por ejemplo, a partir de unos 7 km/h es correr).
- Idea opcional: ver un recorrido real mientras se anda.
  - Street View avanzando según la distancia recorrida. Da saltos de unos 10 m entre fotos, así que parece un pase de fotos.
  - Alternativa más fluida: el mapa 3D fotorrealista de Google, con la cámara moviéndose a la altura de la calle.
  - Con la altura de la ruta, la cinta podría subir la inclinación sola en las cuestas, si acepta órdenes.
  - La API de Google Maps necesita clave y tiene un tramo gratuito: mirar los límites antes de elegir.
- Pendiente: dónde guardarla cuando no se usa. No cabe debajo de la cama. Si se puede quedar montada delante de una pantalla, mejor, porque así cuesta menos ponerse.

### 3. Detección de ejercicios con cámara

- Detección de postura (tipo MediaPipe Pose) **en el programa del PC**, en la CPU, sin usar la gráfica. Así no compite con los modelos ni con los juegos y no necesita turno de GPU Swap.
- Cuenta repeticiones por los ángulos de las articulaciones y puede comprobar que estén bien hechas, por ejemplo que la sentadilla baje lo suficiente.
- Se empieza con pocos ejercicios y se van añadiendo:
  - Fáciles: sentadillas, flexiones, saltos de tijera, zancadas, elevaciones de rodillas y plancha (por tiempo).
  - Más difíciles: abdominales en el suelo y ejercicios con material que tape el cuerpo.
- Desde el programa se pueden añadir varias cámaras. Con varios ángulos se ve mejor lo que una sola cámara no ve, y es más difícil hacer trampa.
- Se muestra en pantalla lo que ve la cámara, con el esqueleto encima.

### 4. Móviles como cámaras

- Móviles dedicados solo a esto (vale uno viejo), siempre enchufados. Si el móvil lo permite, con la carga limitada al 80 %.
- Una app pequeña de Android, porque una página web no puede despertarse sola:
  - En reposo: pantalla y cámara apagadas, solo una conexión mínima con el PC.
  - El programa del PC la enciende a distancia cuando toca hacer ejercicio, y la apaga al terminar.
  - Al enviar: 640×480 a 10 o 15 fotogramas por segundo, comprimido con el chip del propio móvil.
- Para añadir una cámara: código QR en el programa del PC y escanearlo con el móvil.
- Riesgo: Android limita encender la cámara en segundo plano. Hay que probarlo en el móvil concreto (por ejemplo, un servicio en primer plano o encender la pantalla al recibir la orden). En Xiaomi hay que configurar el inicio automático y quitar el ahorro de batería.

### 5. Bloqueo del PC

- Pantalla propia a pantalla completa y siempre delante, no el bloqueo de Windows. Debajo siguen funcionando todos los servicios (Claude, Radio Slop, GPU Swap, Jellyfin, Anyone…).
- Muestra lo que falta del día, por ejemplo «te quedan 20 sentadillas».
- Con el PC bloqueado se puede usar YouTube, Jellyfin y la música, para ver o escuchar algo mientras se anda.
- Salida de emergencia: existe, pero cada vez que se usa queda registrada a la vista en la app, para que no tiente usarla.
- Pendiente: cuándo bloquea (al encender, a una hora fija o cada cierto tiempo).

### 6. Báscula: K-Scale

- Ya están resueltos el protocolo Bluetooth y las fórmulas, comprobadas con la app oficial. También está hecha la app (Tauri 2, Rust y React).
- Decidido (2026-12-12): K-Scale pasa a ser una parte de K-Fitness, y en el futuro se eliminará como programa aparte. El peso es lo que dice si el plan funciona.

### 7. Alimentación

- Lo que toca comer y lo que se ha comido.
- Para no apuntarlo todo a mano, dos opciones a decidir:
  - Leer el código de barras con el móvil en Open Food Facts (gratuito).
  - Escribirlo en texto libre y que Qwen4 calcule las calorías.

### Extra para más adelante

- Que Echo cuente las repeticiones en voz alta o te anime.

## Orden propuesto

1. Comprobar si la cinta tiene Bluetooth y qué protocolo usa: encenderla con la app de MERACH cerrada y escanear desde el PC.
2. Programa del PC con la cinta y el registro de ejercicio.
3. Pantalla de bloqueo, con YouTube, Jellyfin, música y la salida de emergencia.
4. Báscula (K-Scale dentro del programa).
5. Cámaras y detección de ejercicios: primero la app del móvil y la prueba en segundo plano.
6. Alimentación.
7. Extras: recorrido con Street View o 3D, segundo móvil, más ejercicios, Echo.

## Pendiente de decidir o comprobar

- Si la cinta tiene Bluetooth y si habla FTMS.
- Qué móvil o móviles se usan como cámara: marca, modelo y versión de Android.
- Dónde se guarda la cinta.
- Cuándo bloquea el PC.
