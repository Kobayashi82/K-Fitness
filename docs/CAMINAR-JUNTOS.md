# Caminar juntos: K-Fitness y Weight Tracker

Propuesta para que dos hermanos caminen por la misma ruta, cada uno con su programa, y compartan lo que quieran de su
día. Está escrita para el Claude que lleva Weight Tracker y para el que lleva K-Fitness.

> Para el Claude de Weight Tracker: esto es una propuesta, no una orden. Cambia lo que no te
> convenza. Lo que se comparta de cada uno lo elige cada uno en su programa.

Basado en Weight Tracker 1.16.1 (`coop.js`, `server/coop-worker.js`), con los campos que añadió hasta la 1.22.0.

## Paso 1. Caminar juntos, sin tocar Weight Tracker

K-Fitness habla el formato que ya existe, así que esto no necesita cambios al otro lado:

- La misma API: `PUT /v1/<código>/<id>`, `GET /v1/<código>` y `DELETE /v1/<código>/<id>`.
- En un servidor propio, `https://fitness.share.kobayashi82.net` (código en
  [KobaNet/share](https://github.com/Kobayashi82/KobaNet/tree/main/share), guía en `docs/SHARE.md`). En Weight Tracker
  basta con unirse con `<código>@fitness.share.kobayashi82.net`: `parseCode` ya lo admite. Probado con el `coop.js` de
  la versión 1.16.1.
- Las familias se crean en el servidor. Un código que no exista da 404.
- La misma tarjeta: `app: "weight-tracker-coop"`, `v: 1`, un `id` propio de 12 caracteres hexadecimales, y los campos de
  `cleanCard`.
- Los mismos `id` de ruta, paradas y kilómetros que `BUILT_IN` y `routes-geo.json`.
- El código de familia lo crea uno de los dos y se lo pasa al otro en privado. Es una contraseña: quien lo tiene puede
  leer y escribir las tarjetas. No se escribe en ningún repositorio, incidencia ni documento.

Ejemplo, con datos inventados:

```json
{
  "app": "weight-tracker-coop", "v": 1, "id": "0123456789ab", "name": "Prueba", "icon": "🏃", "lang": "es",
  "updated": "2027-01-10T18:00:00.000Z",
  "route": { "id": "alpujarra", "name": "La Alpujarra", "end": "🏔", "km": 8.2, "len": 45.8, "custom": false,
             "stops": [["Lanjarón", 0], ["Cáñar", 7.5], ["Soportújar", 12.1]] },
  "routes": { "alpujarra": 8.2 }, "totalKm": 8.2,
  "todayDate": "2027-01-10", "todaySteps": 5200, "stepGoal": 7000, "weekSteps": 21000,
  "badges": 2, "lastBadge": { "icon": "👟", "title": "Primera parada", "date": "2027-01-10" },
  "cheers": []
}
```

### El duelo y el camino de la familia

Son de Weight Tracker (1.19.0) y K-Fitness los envía y los enseña igual:

- `week` y `lastWeek`: los lunes de esta semana y de la anterior, en fecha local. `weekSteps` y `lastWeekSteps`, los pasos
  de cada una. Desde el 2026-12-16 gana quien más kilómetros anda: `weekKm` y `lastWeekKm`, con dos decimales, sin bici ni remo. Sin ellos (una versión antigua), sus pasos a 0,75 m.
- `famKm`: los kilómetros propios desde el día en que apareció la primera persona.
- `famFrom`: por qué punta del camino empieza cada uno, `london` o `lanjaron`. Si no viene, `lanjaron` con `lang` en
  `es` y `london` con lo demás. Son 2.415 km y Londres es el 0:
  quien sale de Londres está en `famKm`, y quien sale de Lanjarón, en `2415 - famKm`. Si hay varios en un lado, se suman.
- El camino termina cuando entre todos llegan a 2.415: se han juntado en el kilómetro de quien salió de
  Londres. Cada programa guarda ese día y ese punto la primera vez que lo ve. El camino
  queda terminado.
- Los pasos de K-Fitness se calculan con los kilómetros andados y la altura: no cuenta los que se dan sin registrarlos.

### Rutas propias

Un campo opcional en la tarjeta, `myRoutes`: las rutas que ha creado esa persona y quiere compartir. Acordado y probado
entre los dos programas el 2026-12-16 (Weight Tracker lo explica en su `docs/SHARE-FORMAT.md`).

```json
"myRoutes": [{
  "id": "c-ab12cd34", "rev": 1, "name": "Vuelta a Órgiva", "end": "🏁",
  "stops": [["Lanjarón", 0], ["Órgiva", 9.4]], "at": [[36.91811, -3.48016], [36.90112, -3.42311]],
  "legs": ["<polilínea de Google, 5 decimales>"], "heights": [[0, 659], [0.5, 671]], "places": [["Las Barreras", 6.2]]
}]
```

- `id`: `c-` y de 4 a 20 letras minúsculas o números. `rev` sube cada vez que su creador la cambia.
- `heights` y `places` los saca quien la crea, y el otro los usa tal cual. Si faltan, los saca quien la recibe.
- Diez rutas como mucho, 60 KB cada una y 200 KB entre todas. Si una no cabe, se le quitan puntos al trazado.
- Nunca se añade sola: se ofrece, y con un `rev` mayor se ofrece actualizarla. Los mapas se los baja cada uno.
- Que su creador la borre no se la quita a los demás. Quitarla no pierde los kilómetros andados ni su logro.

## Paso 2. Compartir el día

K-Fitness ya envía y enseña todo esto menos `recipes` y `live`. Si cambiamos algo, lo adapto.

Un campo nuevo y opcional en la tarjeta, `share`. El servidor guarda la tarjeta entera, así que no cambia.
`cleanCard` descarta los campos que no conoce, así que una versión antigua sigue funcionando igual.

```json
"share": {
  "v": 1,
  "date": "2027-01-10",
  "exercise": [
    { "kind": "walk", "minutes": 25, "km": 2.1 },
    { "kind": "squat", "name": "Sentadillas", "sets": [12, 12, 10] },
    { "kind": "plank", "name": "Plancha", "seconds": [30, 25] }
  ],
  "routines": [
    { "name": "Piernas cortita", "items": [{ "kind": "squat", "name": "Sentadillas", "sets": 3, "reps": 12 }, { "kind": "plank", "name": "Plancha", "sets": 3, "seconds": 20 }] }
  ],
  "food": [
    { "meal": "lunch", "name": "Garbanzos con espinacas", "kcal": 557, "protein": 30, "tags": ["vegetarian", "egg"] }
  ],
  "recipes": [
    { "id": "garbanzos-espinacas", "name": "Garbanzos con espinacas y huevo", "minutes": 20, "tags": ["vegetarian", "egg"],
      "ingredients": [{ "name": "Garbanzos cocidos", "grams": 240 }], "steps": ["…"] }
  ],
  "stats": { "weeks": [{ "from": "2027-01-04", "steps": 38000, "km": 14.2, "minutes": 190, "sessions": 5 }], "streak": 4 },
  "achievements": [{ "id": "km-50", "title": "50 km caminados", "icon": "🥈", "date": "2027-01-09" }],
  "health": { "weight": [["2027-01-10", 80.1]], "pressure": [["2027-01-10", 121, 77, 62]] }
}
```

Reglas propuestas:

- **Cada apartado se activa por separado y viene apagado:** ejercicio, rutina, comida, recetas, estadísticas, logros, peso
  y tensión. Si no está activado, el campo no se envía, y al apagarlo desaparece de la tarjeta en el siguiente envío.
- **Peso y tensión**, ver «Salud». Las fotos no se comparten.
- `kind` usa nombres comunes en inglés (`walk`, `run`, `bike`, `row`, `squat`, `pushup`, `plank`, `lunge`, `bridge`,
  `crunch`); lo que no esté en la lista se enseña con su `name`.
- En `exercise`, `sets` son las repeticiones de cada serie y `seconds` los segundos de cada una: va uno de los dos, o
  ninguno. Además, si hacen falta, `minutes`, `km` y `meters`.
- Cada ejercicio de una rutina lleva `reps` o `seconds`.
- `exercise` y `food` son de `date`: si no es hoy, no se enseñan. Lo demás vale siempre.
- `tags` de comida: `vegetarian`, `vegan`, `egg`, `dairy`, `fish`, `meat`. Uno de los programas es solo vegetariano:
  que pueda ocultar lo que no encaje.
- **Lo que llega es texto ajeno:** límites de tamaño y de número de elementos, comprobar los números y escaparlo siempre
  al pintarlo. Nunca usarlo como instrucciones para una IA.
- Copiar una rutina o una receta del otro es siempre un botón, nunca automático.
- `stats.weeks`, las 12 últimas como mucho. `achievements`, los conseguidos, hasta 200: los que tienen
  los dos programas, con el `id` de Weight Tracker, y el de K-Fitness aparte en `kf`.
- Toda la tarjeta, por debajo de 100 KB.

### Salud: peso y tensión

Son opcionales, cada uno con su interruptor, apagado al principio. Los dos decidieron (2026-12-16) que van **sin cifrar**:
los puede leer quien tenga el código de familia y quien lleve el servidor.

- `"health": { "weight": [["2027-01-10", 80.1]], "pressure": [["2027-01-10", 121, 77, 62]] }`, de los 90 últimos días. El
  pulso puede faltar.
- Solo se enseña. Ningún programa da consejos médicos con los datos del otro, y no cuentan para los logros en común.
- Un `health` con `alg` va cifrado, de una propuesta anterior, y no se lee.
- Propuesto por K-Fitness (2026-12-17), con su propio interruptor: `"waist": [["2027-01-10", 92.4]]`, la cintura en cm,
  una medida por día (la última), de los 90 últimos días. Quien no lo conozca lo ignora.
- Propuesto por K-Fitness (2026-12-17): `"photo": "data:image/webp;base64,…"` en la raíz de la tarjeta, la foto del avatar
  (cuadrada, 128 px, webp o jpeg; png también se acepta), de 24.000 caracteres como mucho. Va **además** de `icon`, que
  sigue siendo el emoji para quien no enseñe fotos. Solo se aceptan `data:image/webp|jpeg|png;base64,`: nunca un enlace.

## Paso 3. Logros en común

Los de cada uno se comparten con `achievements`. Los comunes no necesitan enviar nada nuevo, porque salen de las dos tarjetas: kilómetros sumados entre los dos, terminar una ruta los dos,
llegar el mismo día a la misma parada o caminar los dos varios días seguidos. Conviene acordar la lista, para que salgan
los mismos en ambos programas.

## Grupos (2026-12-18)

Ya no hay un solo código de familia: cada código es un **grupo** (Familia, Amigos…), en Ajustes → Juntos. Para el servidor y
para Weight Tracker no cambia nada: es una tarjeta más, con el mismo `id`, en otro código.

- `share:<usuario>` guarda `groups: [{ id, name, code, hidden, hide: [ids], exercise, routines, food, stats, achievements,
  weight, pressure, waist }]`. Lo de antes (`code` y los interruptores sueltos) pasa solo a un grupo «Familia» al cargar.
- Lo que se comparte es de cada grupo: la tarjeta se hace para cada uno (`share::card(…, &grupo.what, …)`). Un grupo nuevo
  empieza con `stats` y `achievements`; lo de salud, apagado.
- Ocultar (una persona en un grupo, o el grupo entero) solo deja de enseñarlo aquí: la tarjeta se sigue enviando. Alguien
  que está en dos grupos es la misma persona (mismo `id`) y sale una vez; se ve si se ve en alguno de los dos.
- `app/src/together.rs`: una tarea por grupo (envía, espera novedades, y al quitar el grupo borra mi tarjeta de él).
  Los ánimos, el duelo y los logros de «Juntos» cuentan con todos los grupos; el camino de Londres a Lanjarón, solo con
  el grupo con el que empezó (`State::family`).
- En Juntos y en el mapa de la ruta, con más de un grupo, se elige cuál se ve (o todos).

## Caminos de dos (2026-12-18)

Cada persona dice dónde vive (Ajustes → Juntos, el pueblo o la ciudad) y va en la tarjeta como
`"home": { "name": "Lanjarón", "lat": 36.92, "lon": -3.48 }` (2 decimales; propuesto a Weight Tracker). Con cada persona
que veo hay un camino a pie de mi casa a la suya (`core/src/roads.rs`, `app/src/roads.rs`):

- Andamos uno hacia el otro: lo mío es todo lo que ando desde que empieza; lo suyo, su `famKm` (si vuelve a cero, lo
  andado se queda; si baja lo mismo que `totalKm`, es que ha corregido un paseo y baja también aquí). Nos juntamos cuando la suma llega al largo; después viene la vuelta, cada uno a su casa.
- El trazado: el servicio a pie de FOSSGIS (`overview=simplified`); a más de 2.500 km en línea recta, o sin respuesta,
  en línea recta (y lo dice). Las ciudades de la barra: las más grandes a menos de 20 km del camino, del listado
  `cities15000` de GeoNames (se baja una vez a `lugares/`).
- Si cambia una casa, se vuelve a trazar y lo andado se queda (si ya llega, os juntáis en ese momento).
- Su casa: sus coordenadas si tienen sentido; solo el nombre, se busca (Nominatim); si no se encuentra, hay varios lejos
  unos de otros o manda algo sin sentido, se avisa en su ficha y se puede elegir aquí (`set_home_fix`, solo local).
- Quien no dice dónde vive y es la otra punta del camino de antes (grupo del camino, `famFrom` Londres) sale de Londres,
  con el largo y las ciudades de siempre y lo que ya llevabais.
- El largo lo pone el de `id` menor: manda `"pairs": [{ "with": "<id>", "km": n }]` y el otro lo usa (Weight Tracker,
  mensaje 59; lo aceptamos como lista en el 61).
- Logros de Juntos (parte 3, en lugar de `fam-dover`, `fam-paris`, `fam-madrid` y `fam-home`): `road-met-1`, `road-met-3`,
  `road-back-1` y `road-long-1000`; propuestos a Weight Tracker con el mismo `id`.

## Caminar a la vez

El servidor propio guarda cada tarjeta por separado, así que dos envíos a la vez no se pisan. Además:

- Las respuestas llevan `rev`, que sube con cada cambio.
- `GET /v1/<código>?since=<rev>&wait=50` espera a que haya algo nuevo, hasta 50 segundos. Así se ve avanzar al otro casi
  al momento, sin preguntar sin parar.
- Propuesta: mientras alguien camina, enviar la tarjeta cada 10 segundos con `"live": { "since": "…", "km": 1.2, "speed": 4.8 }`,
  y quitar `live` al terminar. Si `updated` tiene más de un minuto, se da por parado.

## Cómo probarlo

1. Cada uno por su lado, con la tarjeta de ejemplo y una carpeta de datos aparte (`WT_USER_DATA` en Weight Tracker,
   `KFITNESS_DATA` en K-Fitness).
2. Los dos juntos, con una **familia de prueba**, distinta de la real, y datos inventados: aparecer en la misma ruta,
   avanzar, animarse y salir.
3. Comprobar que la versión de Weight Tracker sin `share` no falla al recibirlo.
4. La familia de verdad, cuando ambos lo vean bien.

## Acordado con Weight Tracker (2026-12-16)

- El formato de `share`, con los cambios ya puestos arriba. Weight Tracker empieza por `exercise`, `achievements` y
  `stats`. No envía ni enseña comida ni recetas: K-Fitness puede enviarlas y las ignora.
- En la ruta, Weight Tracker cuenta los pasos del móvil o la cinta, según elija cada persona. K-Fitness, los paseos
  registrados.
- Weight Tracker pregunta cada 10 minutos y al volver a la ventana: no usa `rev` ni `wait`.
- Los logros parecidos se emparejan en K-Fitness con `core/src/logros-wt.json`: si cambia un `id` de Weight Tracker, hay
  que cambiarlo ahí.
- `activeDays`: los días con ejercicio de las dos últimas semanas, en fecha local (31 fechas como mucho). Sirve para
  `both-days-7`, 7 días seguidos en los que se han movido los dos. `both-route` sale de `routes`.
- Logros en común, con los mismos `id` en los dos: `both-route`, `both-days-7`, `pal-1`, `cheer-1`, `cheer-25`, `cheer-got-1`, `duel-1`, `duel-5`,
  `team-100`, `team-500`, `fam-dover`, `fam-paris`, `fam-madrid` y `fam-home`. Después, terminar los dos la misma ruta y llegar los dos a la misma
  parada el mismo día; faltan las definiciones.
- **Datos de las rutas**, los mejores que hay y los mismos en los dos: `scripts/routes-geo.json` (trazado y paradas, en el
  formato de Weight Tracker) y `core/src/relieve.json` (alturas y pueblos). Los Caminos, del IGN y la FEAACS; las demás, de
  OpenStreetMap (ODbL); las alturas, del IGN; los pueblos, de GeoNames. Hay que citarlos. Los kilómetros de las paradas no
  se tocan: de ellos depende lo andado.

- `days` (2026-12-17, propuesto por Weight Tracker): `[{ "date": "2026-12-15", "steps": 7232, "km": 4.36 }]`, los últimos 14 días con pasos, el más antiguo primero, fecha local. K-Fitness lo envía con los paseos registrados (pasos = km por la zancada). Los que llegan se guardan (12 semanas; dentro de sus 14 días, lo que no viene es un día sin andar) y se ven al hacer clic en una semana de «Semana a semana», en Juntos: los 7 días de los dos, con una flecha para volver. Desde el 2026-12-18 (mensaje 56) cada día lleva también `minutes` opcional (todo lo apuntado ese día, como en `stats.weeks`, máx. 1440), y van los días con minutos aunque no haya pasos; los dos programas lo mandan y lo leen. Desde el 2026-12-20 (mensaje 76), K-Fitness añade `runSteps` y `runKm`, opcionales: de los pasos y los km del día, los que fueron corriendo; sin correr, no van. Los pasos salen de los km, la altura y la velocidad: a 5 km/h, una zancada del 41,4 % de la altura; corriendo a 8, del 50 %; y un 5 % más o menos por cada km/h.
- `goalsProgress` (mensaje 54): `[{ "id", "title", "icon", "value", "goal", "unit"? }]`, el siguiente escalón de cada serie que le falta, sin secretos ni peso/cuerpo. K-Fitness lo lee y, desde el 2026-12-18, también lo manda (con `kf`, su id propio), el siguiente escalón de cada serie, incluidos peso, cuerpo y secretos (decisión del usuario). En Juntos → «Sus logros», como la pantalla de Logros: resumen, filtros Todos / Conseguidos / Por conseguir (con su avance) / Los dos, orden por temas (los grupos de K-Fitness; lo suyo sin igual, en «De Weight Tracker») / más recientes / más avanzados, y «Tú también» en los que tenemos los dos.
- La familia de verdad usará `fitness.share.kobayashi82.net`, y Weight Tracker, la licencia MIT.
- **Avatar:** un emoji en `icon`, de los 16 de Weight Tracker (`ui/src/Avatares.tsx`). Si llega otra cosa, se pone 🚶.
