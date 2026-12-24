<div align="center">

# 🏃 K-Fitness

**Tu plan de ejercicio y un aviso para levantarte de la silla.**

Rutinas diarias, cinta de andar, ejercicios contados con cámara,<br>
báscula y alimentación en un solo programa para Windows.

**Español** · [English](README.en.md)

![K-Fitness: la pantalla Hoy, con datos de ejemplo](docs/images/k-fitness.png)

</div>

> **En desarrollo**, pero ya se puede usar. Falta afinar con personas la detección de ejercicios por cámara: casi todos se han
> probado solo con los muñecos.

K-Fitness lleva el plan de ejercicio de cada día, avisa de cuándo toca moverse y comprueba que se cumple. Reúne en un mismo historial los ejercicios, la cinta, el peso y las comidas. Se usa en el PC y, por la web, en el móvil.

## Qué hace

### Ejercicio

- **Asistente**: tus características y unas pruebas físicas para fijar el punto de partida.
- **Plan semanal**: fuerza, cardio y descanso, con subidas graduales y ajustado a lo que se va cumpliendo. El cardio se
  reparte entre andar, correr y bici, unos días por tiempo y otros por kilómetros.
- **Sesión guiada**: un muñeco en 3D hace cada ejercicio y enseña los músculos que trabajan, y una voz indica y anima.
- **Estiramientos**: al acabar, los que van con lo que has hecho, guiados. Si tienes agujetas, el plan afloja en esa zona.
- **Ejercicios con cámara**: detecta la postura en el propio PC, en la CPU, para contar las repeticiones bien hechas y decir
  los fallos en voz alta.
- **Cinta de andar**: lee por Bluetooth velocidad, inclinación, distancia y tiempo, y en las sesiones guiadas la maneja. Con
  una cámara, solo cuenta si se te ve andar.
- **Bicicleta estática**: resistencia y metros a mano. Si no tienes, se quita en Ajustes y el plan no la propone.
- **Rutas**: lo andado avanza por un mapa con relieve, satélite y perfil del terreno, y la cinta sigue sus cuestas. Vienen
  los Caminos de Santiago y varias por Granada, y se pueden crear otras por sitios, en el mapa o con un GPX. También en 3D, donde
  se puede volver a ver, día a día, cómo ha llegado cada uno hasta donde va.

### Salud y comida

- **Báscula**: peso y composición corporal por Bluetooth, con previsión del peso.
- **Tensión y cintura**: recuerda cuándo medirse, siempre en las mismas condiciones, y guía la toma.
- **Informe** para el médico, en PDF.
- **Menú**: calorías ajustadas a la evolución real del peso, recetas según tus gustos, lista de la compra por pasillos y lo
  que queda en casa con su caducidad. Las calorías de lo que se come fuera del menú las estima una IA local.

### Constancia

- **Avisos**: para levantarte cuando llevas mucho rato sentado y para hacer el ejercicio del día.
- **Estadísticas, racha y logros**, y un resumen cada lunes.
- **Tienda**: el ejercicio da puntos para cambiarlos por caprichos o por comodines para la racha.
- **Juntos**: rutas y duelos con otras personas, también con quien use Weight Tracker.
- **Coach**: un chat con una IA local que conoce tus datos.
- **Despertador**, que puede encender el PC, y modo de viaje, que lo calla y congela la racha.

### Datos

- **Móviles como cámaras**: K-Cámara, una app pequeña de Android que el PC enciende cuando toca y que en reposo casi no gasta.
  Sirven también los viejos, desde Android 6. El vídeo no se guarda.
- **Copias automáticas**, y exportar e importar los datos.
- **[BodyLink](https://gitea.kobayashi82.net/Kobayashi82/BodyLink)**: K-Fitness le pasa la cinta para jugar andando, y lo
  andado cuenta aquí.

## Tecnología

Tauri 2 (Rust y React) con un servidor web dentro, para usar la misma interfaz en el PC y en el móvil. La IA es opcional:
un modelo local por Llama-Swap u Ollama, que se elige en Ajustes.

## Qué falta

- Afinar la detección de los 28 ejercicios con grabaciones de personas.
- Ideas: ver el recorrido en 3D, o con Street View, mientras se anda.

## Créditos

Las rutas vienen de [Weight Tracker](https://github.com/yogeshdasa-droid/weight-tracker), con permiso de su autor. Trazado
© colaboradores de [OpenStreetMap](https://www.openstreetmap.org/copyright). Caminos de Santiago: IGN y Federación Española de Asociaciones de Amigos del Camino de Santiago, CC BY 4.0 [ign.es](https://www.ign.es). Alturas: Instituto Geográfico Nacional, CC BY 4.0 [scne.es](https://www.scne.es). Mapas de satélite, topográfico y de calles: IGN, CC BY 4.0 [scne.es](https://www.scne.es) e [ign.es](https://www.ign.es). Terreno de Portugal, y el de lejos en las rutas de fuera de España: Copernicus DEM GLO-90, © DLR e.V. 2010-2014 y © Airbus Defence and Space GmbH 2014-2018, de COPERNICUS por la Unión Europea y la ESA. Lugares: GeoNames, CC BY 4.0. Mapas fuera de España: [OpenFreeMap](https://openfreemap.org) © [OpenMapTiles](https://www.openmaptiles.org/), datos de OpenStreetMap, dibujados por el programa; satélite [EOxCloudless](https://cloudless.eox.at) de EOX, con datos modificados de Copernicus Sentinel 2025, CC BY-NC-SA 4.0; alturas de Copernicus DEM GLO-30. Para crear rutas: buscador [Nominatim](https://nominatim.org) y caminos a pie de [FOSSGIS](https://routing.openstreetmap.de), con datos de OpenStreetMap. Valores de los alimentos: USDA FoodData Central.
La detección de personas es de [YOLOX](https://github.com/Megvii-BaseDetection/YOLOX) y la de postura, de
[MediaPipe](https://github.com/google-ai-edge/mediapipe) (Apache 2.0). Opcionales, para contar en 3D: [RF-DETR](https://github.com/roboflow/rf-detr)
(Apache 2.0) e [InstantHMR](https://github.com/Naturalpad-studio/InstantHMR) (licencia SAM, sin uso comercial), que no se incluyen. El cuerpo del muñeco parte de la malla de
[MakeHuman](https://github.com/makehumancommunity/makehuman) (CC0).

## Compilar

Hacen falta Node y Rust.

```
npm --prefix ui install
npm run tauri build
```

Los mapas de satélite, topográfico y calles de las rutas no están en el repositorio: se bajan aparte, cerca de 1 GB, con
`python scripts/mapas.py` (con `numpy` y `pillow`), y quedan en `bin/mapas`. Sin ellos solo sale el relieve.
Con ellos puestos, el programa baja las alturas de la vista en 3D al abrirse: ocupan unos 20 MB.

Deja el programa en `bin/K-Fitness.exe`. La web queda en el puerto 7110.

### Despertador con una Raspberry (opcional)

Enciende el PC antes de la hora. Necesita `/etc/k-wake.env` con `PC_MAC`, `PC_LAN_IP` y `BROADCAST`, el de KobaNet.

```
sudo install -D -m 644 rpi/despertador.py /opt/k-despertador/despertador.py
sudo install -m 644 rpi/k-despertador.service /etc/systemd/system/
sudo systemctl enable --now k-despertador
```

`python3 /opt/k-despertador/despertador.py --estado` dice cuándo será el próximo.

El plan completo, con lo que falta por decidir, está en [Plan ejercicio.md](Plan%20ejercicio.md).
