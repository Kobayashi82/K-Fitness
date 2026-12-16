<div align="center">

# 🏃 K-Fitness

**Tu plan de ejercicio y un aviso para levantarte de la silla.**

Rutinas diarias, cinta de andar, ejercicios contados con cámara,<br>
báscula y alimentación en un solo programa para Windows.

**Español** · [English](README.en.md)

</div>

> **En desarrollo.** Ya funcionan los avisos para levantarse, la guía para tomarse la tensión y pesarse, el plan
> de la semana, los ejercicios y sesiones con animaciones, las rutas para caminar juntos, el menú con la lista de la
> compra, las estadísticas y los logros, el despertador y la versión web. Lo demás de esta lista está por hacer.

K-Fitness llevará el plan de ejercicio de cada día, avisará de cuándo toca moverse y comprobará que se cumple. Reunirá en un mismo historial los ejercicios, la cinta, el peso y las comidas.

## Qué hará

- **Asistente**: tus características y unas pruebas físicas para fijar el punto de partida.
- **Plan semanal**: fuerza, cardio y descanso, con subidas graduales y ajustado a lo que se va cumpliendo.
- **Historial**: peso, ejercicios, cinta, bicicleta y comidas.
- **Progreso**: lo que más haces, reparto por zonas, récords, constancia y logros.
- **Cinta de andar**: velocidad, inclinación, distancia y tiempo por Bluetooth, si la cinta lo permite. Lo que se ande
  fuera del plan también cuenta.
- **Bicicleta estática**: resistencia y metros a mano.
- **Ejercicios con cámara**: detección de postura en el propio PC, en la CPU, para contar repeticiones y comprobar que
  están bien hechas.
- **Móviles como cámaras**: una app pequeña de Android que el PC enciende cuando toca y que en reposo casi no gasta. Sirven
  también los viejos, desde Android 6.
- **Avisos**: para levantarte cuando llevas mucho rato sentado y para hacer el ejercicio del día.
- **Material**: el plan usa solo lo que tienes, y al añadir material nuevo se amplían los ejercicios.
- **Sesión guiada**: un muñeco en 3D que hace cada ejercicio y enseña los músculos que trabajan, series y tiempo que faltan, y una voz que indica y anima.
- **Báscula**: peso y composición corporal, a partir del trabajo ya hecho en K-Scale.
- **Mediciones**: recuerda cuándo pesarse y tomarse la tensión, siempre en las mismas condiciones.
- **Dieta**: calorías ajustadas a la evolución real del peso, recetas según tus gustos y lista de la compra.

## Tecnología

Tauri 2 (Rust y React) con un servidor web dentro, para usar la misma interfaz en el PC y en el móvil.

## Hoja de ruta

- [x] Pruebas previas: Bluetooth de la cinta y postura en la CPU
- [x] Avisos, perfiles, asistente, historial y báscula
- [x] Cinta, y bicicleta a mano
- [x] Pruebas físicas y plan semanal
- [x] Dieta
- [x] Cámaras: la cinta solo cuenta si andas, y saber si estás en la silla
- [ ] Detección de ejercicios: los 28 y sus fallos, probados con los muñecos; falta con gente de verdad
- [ ] Extras: recorridos con Street View o en 3D

## Créditos

Las rutas vienen de [Weight Tracker](https://github.com/yogeshdasa-droid/weight-tracker), con permiso de su autor. Trazado
© colaboradores de [OpenStreetMap](https://www.openstreetmap.org/copyright). Caminos de Santiago: IGN y Federación Española de Asociaciones de Amigos del Camino de Santiago, CC BY 4.0 [ign.es](https://www.ign.es). Alturas: Instituto Geográfico Nacional, CC BY 4.0 [scne.es](https://www.scne.es). Lugares: GeoNames. Valores de los alimentos: USDA FoodData Central.
La detección de personas es de [YOLOX](https://github.com/Megvii-BaseDetection/YOLOX) y la de postura, de
[MediaPipe](https://github.com/google-ai-edge/mediapipe) (Apache 2.0). El cuerpo del muñeco parte de la malla de
[MakeHuman](https://github.com/makehumancommunity/makehuman) (CC0).

## Compilar

Hacen falta Node y Rust.

```
npm --prefix ui install
npm run tauri build
```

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
