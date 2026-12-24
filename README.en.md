<div align="center">

# 🏃 K-Fitness

**Your exercise plan, and a nudge to get out of the chair.**

Daily routines, treadmill, camera-counted exercises,<br>
scale and food in a single Windows program.

[Español](README.md) · **English**

![K-Fitness: the Today screen, with sample data](docs/images/k-fitness.png)

</div>

> **In development**, but ready to use. Camera exercise detection still needs tuning with real people: most exercises have
> only been tested on the 3D figures.

K-Fitness keeps each day's exercise plan, tells you when it is time to move and checks that it gets done. Exercises,
treadmill, weight and meals share a single history. It runs on the PC and, through the web, on the phone. The interface is in Spanish.

## What it does

### Exercise

- **Assistant**: your characteristics, plus fitness tests to set the starting point.
- **Weekly plan**: strength, cardio and rest, with gradual increases, adjusted to what actually gets done. Cardio is shared
  between walking, running and cycling, some days by time and others by distance.
- **Guided session**: a 3D figure does each exercise and shows the muscles at work, while a voice guides and encourages.
- **Stretches**: guided ones after exercise, matched to what you just did. If you are sore, the plan eases off there.
- **Camera exercises**: pose detection on the PC itself, on the CPU, to count the repetitions done properly and call out
  mistakes.
- **Treadmill**: reads speed, incline, distance and time over Bluetooth, and drives it in guided sessions. With a camera, it
  only counts while you are seen walking.
- **Exercise bike**: resistance and metres entered by hand. If you do not have one, turn it off in the settings and the plan
  leaves it out.
- **Routes**: what you walk moves you along a map with relief, satellite view and terrain profile, and the treadmill follows
  its slopes. The Caminos de Santiago and several routes around Granada are included, and you can create others from places,
  on the map or from a GPX file. Also in 3D, where you can replay, day by day, how everyone
  got to where they are.

### Health and food

- **Scale**: weight and body composition over Bluetooth, with a weight forecast.
- **Blood pressure and waist**: reminds you when to measure, always under the same conditions, and guides you through it.
- **Report** for the doctor, as a PDF.
- **Menu**: calories adjusted to how weight really changes, recipes to your taste, a shopping list by aisle and what is left
  at home with its expiry dates. A local AI estimates the calories of anything eaten outside the menu.

### Keeping it up

- **Reminders**: to stand up after sitting for too long and to do the day's exercise.
- **Statistics, streak and achievements**, and a summary every Monday.
- **Shop**: exercise earns points to spend on treats or on jokers that save the streak.
- **Together**: routes and duels with other people, including Weight Tracker users.
- **Coach**: a chat with a local AI that knows your data.
- **Alarm clock**, which can turn the PC on, and a travel mode that silences it and freezes the streak.

### Data

- **Phones as cameras**: K-Cámara, a small Android app that the PC turns on when needed and that uses almost nothing at rest.
  Old phones work too, from Android 6. Video is not stored.
- **Automatic backups**, plus data export and import.
- **[BodyLink](https://gitea.kobayashi82.net/Kobayashi82/BodyLink)**: K-Fitness passes it the treadmill so you can play by
  walking, and what you walk counts here.

## Technology

Tauri 2 (Rust and React) with a built-in web server, so the same interface works on the PC and the phone. The AI is optional:
a local model through Llama-Swap or Ollama, chosen in the settings.

## What is left

- Tuning the detection of the 28 exercises with recordings of real people.
- Ideas: seeing the route in 3D, or with Street View, while walking.

## Credits

Routes from [Weight Tracker](https://github.com/yogeshdasa-droid/weight-tracker), with its author's permission. Paths ©
[OpenStreetMap](https://www.openstreetmap.org/copyright) contributors. Caminos de Santiago: IGN and Federación Española de Asociaciones de Amigos del Camino de Santiago, CC BY 4.0 [ign.es](https://www.ign.es). Heights: Instituto Geográfico Nacional, CC BY 4.0 [scne.es](https://www.scne.es). Satellite, topographic and street maps: IGN, CC BY 4.0 [scne.es](https://www.scne.es) and [ign.es](https://www.ign.es). Terrain of Portugal, and the distant terrain of routes outside Spain: Copernicus DEM GLO-90, © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018, provided under COPERNICUS by the European Union and ESA. Places: GeoNames, CC BY 4.0. Maps outside Spain: [OpenFreeMap](https://openfreemap.org) © [OpenMapTiles](https://www.openmaptiles.org/), OpenStreetMap data, drawn by the program; satellite [EOxCloudless](https://cloudless.eox.at) by EOX, modified Copernicus Sentinel 2025 data, CC BY-NC-SA 4.0; heights from Copernicus DEM GLO-30. To create routes: [Nominatim](https://nominatim.org) search and walking paths by [FOSSGIS](https://routing.openstreetmap.de), with OpenStreetMap data. Food values: USDA FoodData Central.
Person detection is by [YOLOX](https://github.com/Megvii-BaseDetection/YOLOX) and pose detection by
[MediaPipe](https://github.com/google-ai-edge/mediapipe) (Apache 2.0). Optional, to count in 3D: [RF-DETR](https://github.com/roboflow/rf-detr)
(Apache 2.0) and [InstantHMR](https://github.com/Naturalpad-studio/InstantHMR) (SAM License, non-commercial), not included. The figure's body is based on the
[MakeHuman](https://github.com/makehumancommunity/makehuman) mesh (CC0).

## Building

Node and Rust are required.

```
npm --prefix ui install
npm run tauri build
```

The satellite, topographic and street maps of the routes are not in the repository: download them, about 1 GB, with
`python scripts/mapas.py` (needs `numpy` and `pillow`) into `bin/mapas`. Without them, only the relief is shown.
Once they are there, the program downloads the heights for the 3D view when it starts: they take about 20 MB.

The program ends up in `bin/K-Fitness.exe`. The web version uses port 7110.

### Alarm clock with a Raspberry (optional)

It turns the PC on before the alarm. It needs `/etc/k-wake.env` with `PC_MAC`, `PC_LAN_IP` and `BROADCAST`, KobaNet's.

```
sudo install -D -m 644 rpi/despertador.py /opt/k-despertador/despertador.py
sudo install -m 644 rpi/k-despertador.service /etc/systemd/system/
sudo systemctl enable --now k-despertador
```

`python3 /opt/k-despertador/despertador.py --estado` tells when the next one is.

The full plan, including what is still undecided, is in [Plan ejercicio.md](Plan%20ejercicio.md) (in Spanish).
