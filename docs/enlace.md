# Enlace con otros programas (BodyLink)

K-Fitness tiene la **única** conexión Bluetooth con la cinta (y, cuando los haya, con el sensor de la bici y las
cámaras). Los demás programas del PC, como BodyLink, reciben los datos de K-Fitness y le piden los cambios. Así lo que se
anda jugando también cuenta en K-Fitness: en el plan, en la ruta y en el historial.

## Conexión

- TCP en `127.0.0.1:7111`. Solo desde el mismo PC: no se abre a la red de casa, porque desde aquí se mueve la cinta.
- Un mensaje por línea, en JSON (UTF-8, terminado en `\n`), en los dos sentidos.
- Al conectar, K-Fitness manda `hello`. Después, cada dato de la cinta según llega (unas dos veces por segundo) y las
  respuestas a las órdenes.
- Se pueden conectar varios programas a la vez. Si uno se queda atrás leyendo, se salta los datos viejos.
- Si K-Fitness no está abierto, no hay nada escuchando: reintentar cada pocos segundos.

## De K-Fitness al programa

```json
{"type":"hello","app":"K-Fitness","version":1,
 "devices":{"treadmill":true,"bike":false,"cameras":0},
 "range":{"speed":[0.8,12.0],"incline":[0.0,15.0]},
 "guided":false,
 "treadmill":{"type":"treadmill","connected":true,"t":1734300000000,"phase":"running","speed":4.5,"incline":2,"meters":820,"seconds":640}}

{"type":"treadmill","connected":true,"t":1734300000500,"phase":"running","speed":4.5,"incline":2.0,"meters":821.0,"seconds":641}
{"type":"treadmill","connected":false}
```

- `phase`: `idle` (parada), `countdown` (cuenta atrás antes de moverse), `running`, `stopping` (frenando: alguien la ha
  parado), `paused`, `fault` (avería o llave de seguridad quitada).
- `speed` en km/h, `incline` en %, `meters` y `seconds` desde que arrancó (siguen tras una pausa; parada, a cero).
- `t`: milisegundos desde 1970 (hora del PC), al recibirlo K-Fitness.
- `range`: lo que da la cinta. Lo que se pida fuera se recorta a esto. **Los límites de verdad los pone cada programa**
  (decisión del usuario): K-Fitness no aplica aquí los máximos de sus Ajustes, que son para sus sesiones.
- `guided`: hay una sesión guiada de K-Fitness llevando la cinta; mientras, no acepta cambios de otros programas.

## Del programa a K-Fitness

Cada orden puede llevar un `id` (cualquier valor), que vuelve en la respuesta.

```json
{"id":1,"cmd":"status"}
{"id":2,"cmd":"set","speed":5.5}
{"id":3,"cmd":"set","incline":4}
{"id":4,"cmd":"stop"}
{"id":5,"cmd":"start"}
{"id":6,"cmd":"playing","on":true}
```

Respuestas:

```json
{"type":"ok","id":2,"result":{"speed":5.5,"incline":2.0}}
{"type":"error","id":3,"error":"la cinta no está en marcha"}
```

- `status`: vuelve a mandar lo de `hello` en `result`.
- `set`: velocidad y/o inclinación. Solo con la cinta **en marcha** (`running`) y sin sesión guiada; recortado a `range`.
  La cinta tarda unos segundos en llegar: lo que manda es la velocidad que marca, no la pedida.
  **Tras cada orden, la cinta no manda datos durante 1,5 segundos** (medido), y con órdenes seguidas, ninguno: esperar a
  un dato nuevo antes de mandar la siguiente.
- `stop`: siempre que esté conectada. Es la orden de seguridad (por ejemplo, si la cámara ve que no hay pasos).

- `start`: la pone en marcha, con su cuenta atrás (unos 3 segundos, no se puede quitar); sale a 0,8 km/h. Solo **parada o en pausa** (`idle`, `paused`), con la
  llave de seguridad puesta y sin sesión guiada. El programa tiene que pedirlo solo por un gesto claro de quien está
  encima (en BodyLink, mantener el stick adelante). El `ok` dice que la orden ha salido; que se mueve, lo dice `phase`.

- `playing`: se está jugando (`true`) o ya no (`false`). Lo andado mientras tanto cuenta para todo, pero en la ruta solo si
  está marcado en Ajustes → Cinta y bici. Vale hasta que el programa diga lo contrario o se desconecte.

Las sesiones de K-Fitness siguen sin arrancar nunca la cinta: ahí la arranca quien está encima, con su botón.

## Lo que ve la cámara

Con la cinta en marcha, si hay una cámara puesta para la cinta (Ajustes → Cámaras) y está activado «Contar con la cámara»
(Ajustes → Cinta y bici), con cada dato de la cinta:

```json
{"type":"steps","t":1734300000500,"walking":true}
```

- `walking`: `true`, alguien anda en ella; `false`, nadie (quieto en los laterales, o no está subido); `null`, no hay cámara
  o aún no lo sabe. Ver que alguien se ha parado tarda unos 2,5 segundos desde el último paso.
- La cámara se enciende sola con la cinta en marcha y se apaga al pararla. Sin cinta en marcha no llega nada.

## Lo que vendrá

Con la misma conexión, cuando existan:

- `{"type":"bike", ...}`: cadencia (pedaladas por minuto) del ESP32 de la bici.
- `{"type":"pose", ...}`: los puntos del cuerpo de cada cámara, con su nombre, su sitio (ejercicio, cinta, escritorio…) y
  su vista (lateral, frontal…). K-Fitness ya tiene las cámaras y saca los puntos; falta repartirlos.

Lo que no sepa un programa (un `type` nuevo), lo ignora: así se puede ampliar sin romper a nadie. Si algo cambia de forma
incompatible, sube `version`.
