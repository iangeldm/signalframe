# SPEC 25 — Espectadores a la vista

> **Estado:** Implementado
> **Depende de:** SPEC 24
> **Fecha:** 2026-12-23
> **Objetivo:** Saber de un vistazo cuánta gente hay, en total y en cada plataforma.

## Alcance

**Dentro:**

- Barra superior: total y desglose por plataforma. Con una sola, sólo su número.
- Panel del chat: el número junto al logo de cada plataforma.
- «—» en las plataformas donde se emite y que no han contestado.
- Espectadores de Kick, además de Twitch y YouTube.

**Fuera:**

- Histórico y máximos de espectadores.
- Plataformas sin cuenta ni canal configurados: no hay de dónde leerlos.

## Decisiones

- **Pasa de la barra de estado a la superior**, junto a «EN VIVO». No se repite abajo.
- **Se preguntan cada minuto y sólo en directo**, como hasta ahora: recién empezado sale «—».
- **«—» no es cero.** El total suma sólo a quien ha contestado; el texto al pasar el ratón lo detalla.
- **Los números grandes se acortan hacia abajo** («12,3 K»): nunca se enseñan más de los que hay.

## Criterios de aceptación

- [x] Una plataforma sin respuesta se ve y no altera el total.
- [x] Sin datos y sin emitir no ocupa sitio.
- [x] El panel sólo se repinta si cambia algún número.
- [ ] Los números coinciden con los de cada plataforma en un directo real.
