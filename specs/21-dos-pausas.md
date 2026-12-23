# SPEC 21 — Pausa del directo y pausa de la grabación

> **Estado:** Implementado
> **Depende de:** SPEC 14
> **Fecha:** 2026-12-23
> **Objetivo:** Pausar la grabación sin acabar con varios archivos, y no confundirla con la pausa del directo.

## Alcance

**Dentro:**

- «Pausar directo» (escena de descanso y micro silenciado) pasa a estar debajo de «Iniciar transmisión».
- «Pausar», junto a «Repetición», pausa la grabación. Sólo se puede pulsar mientras se graba.
- Al reanudar se sigue en el mismo MP4, sin hueco, sin recodificar y con el audio alineado.
- Atajo de teclado «Pausar o reanudar la grabación».
- Aviso de grabación en pausa en la barra superior y en la de estado. El contador sólo suma lo grabado.

**Fuera:**

- Pausar la repetición instantánea.
- Quitar trozos ya grabados.

## Decisiones

- **Se corta en el grabador, no en el codificador.** El directo y la repetición pueden compartirlo y no se enteran.
- **Se reanuda en un keyframe.** Con codificador propio se pide al momento. Si se comparte con el directo no se fuerza, porque lo pagarían en calidad los espectadores: se espera al siguiente (2 s por defecto).
- **Imagen y sonido se adelantan lo mismo**, así que la sincronía no se mueve en cada pausa.
- **No está entre las acciones del ratón**, igual que emitir y grabar: un clic sin querer dejaría la grabación parada.

## Criterios de aceptación

- [x] Con dos pausas sale un solo archivo, con tiempos continuos.
- [x] Imagen y sonido conservan su distancia tras cada pausa.
- [x] Pausar sin estar grabando no hace nada.
- [x] Detener en pausa cierra bien el archivo.
