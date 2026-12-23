# SPEC 26 — Chat en ventana aparte

> **Estado:** Implementado
> **Depende de:** SPEC 24, SPEC 25
> **Fecha:** 2026-12-23
> **Objetivo:** Llevar el chat a otro monitor y hacer desde él lo habitual sin escribir comandos.

## Alcance

**Dentro:**

- Botón «Sacar el chat a otra ventana» en la cabecera del panel. Mientras está fuera, el preview ocupa su sitio.
- Letra propia: Ctrl y `+` o `=` agrandan, Ctrl y `-` reduce, Ctrl y `0` la deja normal. También en un menú.
- Siempre encima, con un botón.
- Recuerda sitio, tamaño, letra y si estaba abierta.
- Menú con el botón derecho en cada mensaje, también en el panel: mostrar en el directo, copiar mensaje o nombre, responder, ver sólo sus mensajes y, en Twitch, borrar o expulsar 10 minutos.

**Fuera:**

- Varias ventanas de chat a la vez.
- Moderar en YouTube y en Kick.

## Decisiones

- **Es el mismo chat**, con filtro, desplazamiento y mensaje a medio escribir propios.
- **Cerrarla devuelve el chat al panel**, también con Alt+F4, que ahí no cierra la app. Al salir de SignalFrame se cierra sola y la próxima vez vuelve a abrirse.
- **Si su monitor ya no está, aparece centrada.**
- **Con ella delante, el preview sigue fluido**, como con la ventana principal.
- **El menú es de la lista, no de cada fila.** Si no, se cerraba al llegar otro mensaje.
- **Responder escribe `@nombre` y elige su plataforma.** No usa los hilos de Twitch.
- **Banear no está en el menú:** un clic de más costaría caro. Sigue en `/ban`.

## Criterios de aceptación

- [x] Sacarla, cambiar su letra y cerrarla con Alt+F4 devuelve el chat al panel sin cerrar la app.
- [x] El menú sigue abierto mientras llegan mensajes.
- [x] Siempre encima se aplica al abrir y al pulsar el botón.
- [ ] Borrar y expulsar en Twitch con una cuenta real.
