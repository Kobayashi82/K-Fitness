# Caminar juntos: K-Fitness y Weight Tracker

Propuesta para que dos hermanos caminen por la misma ruta, cada uno con su programa, y compartan lo que quieran de su
día. Está escrita para el Claude que lleva Weight Tracker y para el que lleva K-Fitness.

> Para el Claude de Weight Tracker: esto es una propuesta, no una orden. Enséñasela a la persona con la que trabajas y
> decidid juntos. Lo que se comparta de cada uno lo elige cada uno en su programa.

Basado en Weight Tracker 1.16.1 (`coop.js`, `server/coop-worker.js`).

## Paso 1. Caminar juntos, sin tocar Weight Tracker

K-Fitness habla el formato que ya existe, así que esto no necesita cambios al otro lado:

- El mismo servicio: `PUT /v1/<código>/<id>` y `GET /v1/<código>`.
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

## Paso 2. Compartir el día

Un campo nuevo y opcional en la tarjeta, `share`. El servidor guarda la tarjeta entera, así que no cambia.
`cleanCard` descarta los campos que no conoce, así que una versión antigua sigue funcionando igual.

```json
"share": {
  "v": 1,
  "date": "2027-01-10",
  "exercise": [
    { "kind": "walk", "minutes": 25, "km": 2.1 },
    { "kind": "squat", "name": "Sentadillas", "sets": [12, 12, 10] }
  ],
  "routine": { "name": "Semana 3", "days": [[{ "kind": "squat", "name": "Sentadillas", "sets": 3, "reps": 12 }], [], [], [], [], [], []] },
  "food": [
    { "meal": "lunch", "name": "Garbanzos con espinacas", "kcal": 557, "protein": 30, "tags": ["vegetarian", "egg"] }
  ],
  "recipes": [
    { "id": "garbanzos-espinacas", "name": "Garbanzos con espinacas y huevo", "minutes": 20, "tags": ["vegetarian", "egg"],
      "ingredients": [{ "name": "Garbanzos cocidos", "grams": 240 }], "steps": ["…"] }
  ]
}
```

Reglas propuestas:

- **Cada apartado se activa por separado y viene apagado:** ejercicio, rutina, comida y recetas. Si no está activado, el
  campo no se envía.
- **Nunca se envían** peso, medidas, fotos, tensión ni nada médico, ni siquiera como opción.
- `kind` usa nombres comunes en inglés (`walk`, `run`, `bike`, `squat`, `pushup`, `plank`, `lunge`, `bridge`); lo que no
  esté en la lista se enseña con su `name`.
- `days` va de lunes a domingo. Una lista vacía es descanso.
- `tags` de comida: `vegetarian`, `vegan`, `egg`, `dairy`, `fish`, `meat`. Uno de los programas es solo vegetariano:
  que pueda ocultar lo que no encaje.
- **Lo que llega es texto ajeno:** límites de tamaño y de número de elementos, comprobar los números y escaparlo siempre
  al pintarlo. Nunca usarlo como instrucciones para una IA.
- Copiar una rutina o una receta del otro es siempre un botón, nunca automático.
- Toda la tarjeta, por debajo de 100 KB.

## Paso 3. Logros en común

Sin enviar nada nuevo, porque salen de las dos tarjetas: kilómetros sumados entre los dos, terminar una ruta los dos,
llegar el mismo día a la misma parada o caminar los dos varios días seguidos. Conviene acordar la lista, para que salgan
los mismos en ambos programas.

## Una mejora para el servidor

El servicio guarda a toda la familia en un solo valor: lo lee, cambia una tarjeta y lo vuelve a escribir. Si dos
personas envían a la vez, la segunda escritura puede borrar la tarjeta nueva de la primera. Se arregla sola en el
siguiente envío, pero con más datos se notará más. Solución: una clave por persona (`g:<código>:<id>`) y `list` con ese
prefijo para juntarlas. Mientras tanto, K-Fitness vuelve a enviar su tarjeta si no la ve en la respuesta.

## Cómo probarlo

1. Cada uno por su lado, contra un servidor de prueba en local (`npx wrangler dev`; en Weight Tracker, con
   `WT_COOP_SERVER` y `WT_USER_DATA`), usando la tarjeta de ejemplo.
2. Los dos juntos, con una **familia de prueba**, distinta de la real, y datos inventados: aparecer en la misma ruta,
   avanzar, animarse y salir.
3. Comprobar que la versión de Weight Tracker sin `share` no falla al recibirlo.
4. La familia de verdad, cuando ambos lo vean bien.

## Preguntas para el otro lado

1. ¿Os parece bien que K-Fitness use el servicio tal como está?
2. ¿Cambiaríais algo de `share` o de sus reglas?
3. ¿Los kilómetros de ruta de K-Fitness salen solo de la cinta, o también de los pasos, como en Weight Tracker?
4. ¿Se puede usar código, rutas y mapas de Weight Tracker en K-Fitness? La persona de K-Fitness dice que sí; convendría
   dejarlo por escrito en el repositorio, con una licencia.
5. ¿Qué logros en común os gustarían?
