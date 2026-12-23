# SPEC 14 — Audio, atajos y herramientas para jugar en directo

> **Estado:** Implementado
> **Depende de:** SPEC 13
> **Fecha:** 2026-12-22
> **Objetivo:** Traer lo más útil de OBS Studio y lo que facilita emitir jugando, sin que lo que no se usa gaste nada.

No se ha copiado código de OBS: sólo se han estudiado sus funciones.

## Alcance

**Dentro:**

- Cadena de filtros por entrada (13 tipos, 3 preajustes), audio por aplicación, más micrófonos y atenuación al hablar.
- Atajos globales y pulsar para hablar.
- Repetición instantánea a partir del vídeo ya codificado.
- Croma, brillo, contraste, saturación y espejo; transición Deslizar.
- Pausa con un botón, plantillas de escena, escenas automáticas por aplicación y modo juego.
- Chat de Twitch sin cuenta, Client ID en Ajustes y marcadores.
- Copia y restauración de la configuración e importación de OBS desde Ajustes.

**Fuera:**

- VST3, obs-websocket, cámara virtual, SRT/WHIP, pistas múltiples y modo estudio: siguen en el roadmap.

## Decisiones

- **Entrada en bruto en vez de gancho o `RegisterHotKey`.** No añade latencia al juego, no le quita la tecla y avisa de cuándo se suelta. A cambio, el juego también la recibe.
- **RNNoise (`nnnoiseless`, BSD-3) para el ruido.** Corre en CPU: la GPU queda para el juego.
- **La repetición guarda paquetes codificados**, con un tope de 768 MiB. Si ya se emite o se graba, no hay otro codificador.
- **Croma y color en el shader que ya dibuja cada capa.** No hay pasadas nuevas.
- **El modo juego baja el preview a 5 fps** en vez de apagarlo: en un segundo monitor se sigue viendo que todo funciona.
- **Las escenas automáticas sólo actúan al cambiar de aplicación**, para no pisar una elección a mano.

## Lo que no está en este spec

- Vúmetro de las entradas adicionales: sólo muestran si hay señal.
