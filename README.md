<div align="center">

# 🏃 K-Fitness

**Tu plan de ejercicio, con el PC bloqueado hasta que lo cumplas.**

Rutinas diarias, cinta de andar, ejercicios contados con cámara,<br>
báscula y alimentación en un solo programa para Windows.

**Español** · [English](README.en.md)

</div>

> **En planificación.** Todavía no hay nada programado. Lo que sigue es lo que hará, y puede cambiar.

K-Fitness llevará el plan de ejercicio de cada día, comprobará que se cumple y no dejará usar el PC hasta que esté
hecho. Reunirá en un mismo historial los ejercicios, la cinta, el peso y las comidas.

## Qué hará

- **Perfiles**: un asistente con las características de cada persona y unas pruebas físicas para fijar el punto de partida.
- **Plan semanal**: fuerza, cardio y descanso, con subidas graduales y ajustado a lo que se va cumpliendo.
- **Historial**: peso, ejercicios, cinta, bicicleta y comidas.
- **Cinta de andar**: velocidad, inclinación, distancia y tiempo por Bluetooth, si la cinta lo permite. Lo que se ande
  fuera del plan también cuenta.
- **Bicicleta estática**: resistencia y metros a mano.
- **Ejercicios con cámara**: detección de postura en el propio PC, en la CPU, para contar repeticiones y comprobar que
  están bien hechas.
- **Móviles como cámaras**: una app pequeña de Android que el PC enciende cuando toca y que en reposo casi no gasta.
- **Bloqueo del PC**: una pantalla completa con lo que falta del día. Los servicios siguen funcionando y se puede usar
  YouTube, Jellyfin y la música. Tiene salida de emergencia, pero cada uso queda a la vista.
- **Báscula**: peso y composición corporal, a partir del trabajo ya hecho en K-Scale.
- **Dieta**: calorías ajustadas a la evolución real del peso, recetas y lista de la compra.

## Tecnología

Tauri 2 (Rust y React) con un servidor web dentro, para usar la misma interfaz en el PC y en el móvil.

## Hoja de ruta

- [ ] Pruebas previas: Bluetooth de la cinta, bloqueo y postura en la CPU
- [ ] Perfiles, asistente, historial y báscula
- [ ] Cinta, y bicicleta a mano
- [ ] Pruebas físicas y plan semanal
- [ ] Pantalla de bloqueo
- [ ] Dieta
- [ ] Cámaras y detección de ejercicios
- [ ] Extras: recorridos con Street View o en 3D

El plan completo, con lo que falta por decidir, está en [Plan ejercicio.md](Plan%20ejercicio.md).
