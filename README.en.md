<div align="center">

# 🏃 K-Fitness

**Your exercise plan, with the PC locked until you complete it.**

Daily routines, treadmill, camera-counted exercises,<br>
scale and food in a single Windows program.

[Español](README.md) · **English**

</div>

> **In planning.** Nothing has been built yet. What follows is what it will do, and it may change.

K-Fitness will keep each day's exercise plan, check that it gets done and block the PC until it is. Exercises,
treadmill, weight and meals will share a single history.

## What it will do

- **Profiles**: a setup assistant for each person's characteristics, plus fitness tests to set the starting point.
- **Weekly plan**: strength, cardio and rest, with gradual increases, adjusted to what actually gets done.
- **History**: weight, exercises, treadmill, bike and meals.
- **Treadmill**: speed, incline, distance and time over Bluetooth, if the treadmill allows it. Walking outside the plan
  counts too.
- **Exercise bike**: resistance and metres entered by hand.
- **Camera exercises**: pose detection on the PC itself, on the CPU, to count repetitions and check they are done
  properly.
- **Phones as cameras**: a small Android app that the PC turns on when needed and that uses almost nothing at rest.
- **PC lock**: a full screen showing what is left for the day. Services keep running, and YouTube, Jellyfin and music
  remain available. There is an emergency exit, but every use stays in plain sight.
- **Scale**: weight and body composition, building on the work already done in K-Scale.
- **Diet**: calories adjusted to how weight really changes, recipes and a shopping list.

## Technology

Tauri 2 (Rust and React) with a built-in web server, so the same interface works on the PC and the phone.

## Roadmap

- [ ] Early tests: treadmill Bluetooth, PC lock and pose detection on the CPU
- [ ] Profiles, assistant, history and scale
- [ ] Treadmill, and bike by hand
- [ ] Fitness tests and weekly plan
- [ ] Lock screen
- [ ] Diet
- [ ] Cameras and exercise detection
- [ ] Extras: Street View or 3D routes

The full plan, including what is still undecided, is in [Plan ejercicio.md](Plan%20ejercicio.md) (in Spanish).
