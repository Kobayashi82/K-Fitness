<div align="center">

# 🏃 K-Fitness

**Your exercise plan, and a nudge to get out of the chair.**

Daily routines, treadmill, camera-counted exercises,<br>
scale and food in a single Windows program.

[Español](README.md) · **English**

</div>

> **In development.** Stand-up reminders, the guide for taking blood pressure and weight, the weekly plan,
> animated exercises and sessions, routes to walk together, the menu with its shopping list, statistics and achievements, the alarm clock and the web
> version already work. Everything else on this list is still to be done.

K-Fitness will keep each day's exercise plan, tell you when it is time to move and check that it gets done. Exercises,
treadmill, weight and meals will share a single history.

## What it will do

- **Assistant**: your characteristics, plus fitness tests to set the starting point.
- **Weekly plan**: strength, cardio and rest, with gradual increases, adjusted to what actually gets done.
- **History**: weight, exercises, treadmill, bike and meals.
- **Progress**: what you do most, balance between body areas, records, consistency and achievements.
- **Treadmill**: speed, incline, distance and time over Bluetooth, if the treadmill allows it. Walking outside the plan
  counts too.
- **Exercise bike**: resistance and metres entered by hand.
- **Camera exercises**: pose detection on the PC itself, on the CPU, to count repetitions and check they are done
  properly.
- **Phones as cameras**: a small Android app that the PC turns on when needed and that uses almost nothing at rest. Old ones work too, from
  Android 6.
- **Reminders**: to stand up after sitting for too long and to do the day's exercise.
- **Equipment**: the plan only uses what you own, and adding new equipment unlocks more exercises.
- **Guided session**: a 3D figure that does each exercise and shows the muscles at work, sets and time left, and a voice that guides and encourages.
- **Scale**: weight and body composition, building on the work already done in K-Scale.
- **Measurements**: reminds you when to weigh yourself and take your blood pressure, always under the same conditions.
- **Diet**: calories adjusted to how weight really changes, recipes to your taste and a shopping list.

## Technology

Tauri 2 (Rust and React) with a built-in web server, so the same interface works on the PC and the phone.

## Roadmap

- [x] Early tests: treadmill Bluetooth and pose detection on the CPU
- [x] Reminders, profiles, assistant, history and scale
- [x] Treadmill, and bike by hand
- [x] Fitness tests and weekly plan
- [x] Diet
- [x] Cameras: the treadmill only counts while you walk, and knowing whether you are in the chair
- [ ] Exercise detection: all 28 and their mistakes, tested on the figures; real people still to come
- [ ] Extras: Street View or 3D routes

## Credits

Routes from [Weight Tracker](https://github.com/yogeshdasa-droid/weight-tracker), with its author's permission. Paths ©
[OpenStreetMap](https://www.openstreetmap.org/copyright) contributors. Caminos de Santiago: IGN and Federación Española de Asociaciones de Amigos del Camino de Santiago, CC BY 4.0 [ign.es](https://www.ign.es). Heights: Instituto Geográfico Nacional, CC BY 4.0 [scne.es](https://www.scne.es). Satellite, topographic and street maps: IGN, CC BY 4.0 [scne.es](https://www.scne.es) and [ign.es](https://www.ign.es). Terrain of Portugal: Copernicus DEM GLO-90, © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018, provided under COPERNICUS by the European Union and ESA. Places: GeoNames, CC BY 4.0. Maps outside Spain: [OpenFreeMap](https://openfreemap.org) © [OpenMapTiles](https://www.openmaptiles.org/), OpenStreetMap data, drawn by the program; satellite [EOxCloudless](https://cloudless.eox.at) by EOX, modified Copernicus Sentinel 2025 data, CC BY-NC-SA 4.0; heights from Copernicus DEM GLO-30. To create routes: [Nominatim](https://nominatim.org) search and walking paths by [FOSSGIS](https://routing.openstreetmap.de), with OpenStreetMap data. Food values: USDA FoodData Central.
Person detection is by [YOLOX](https://github.com/Megvii-BaseDetection/YOLOX) and pose detection by
[MediaPipe](https://github.com/google-ai-edge/mediapipe) (Apache 2.0). The figure's body is based on the
[MakeHuman](https://github.com/makehumancommunity/makehuman) mesh (CC0).

## Building

Node and Rust are required.

```
npm --prefix ui install
npm run tauri build
```

The satellite, topographic and street maps of the routes are not in the repository: download them, about 1 GB, with
`python scripts/mapas.py` (needs `numpy` and `pillow`) into `bin/mapas`. Without them, only the relief is shown.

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
