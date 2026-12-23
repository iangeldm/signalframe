# SPEC 29 — Menos consumo

> **Estado:** Implementado
> **Depende de:** SPEC 15
> **Fecha:** 2026-12-23
> **Objetivo:** Gastar menos sin que se note en lo que ves, oyes o emites.

## Alcance

**Dentro:**

- Con la ventana minimizada, la interfaz deja de despertarse en cada refresco del monitor.
- Los micrófonos se consultan cuando Windows avisa de un cambio, no cada segundo.
- Los vúmetros se leen 20 veces por segundo en silencio total, en vez de 60.

**Fuera:**

- El motor de vídeo, la mezcla de audio y la codificación: no se tocan.
- Limitar los fps de las páginas web por dentro. Es lo que más gasta con un overlay animado (un 25 % de un núcleo en el proceso de WebView2), pero cambiaría cómo se ven.

## Medidas

CPU de SignalFrame en millones de ciclos por segundo, media de 8 s en el mismo equipo. Sin contar los procesos de WebView2.

| Perfil | Ventana | Antes | Después |
| --- | --- | --- | --- |
| Reposo, sin audio | Minimizada | 136 | 32 |
| Reposo, sin audio | Visible | 115 | 107 |
| Micro, sistema y overlay web | Minimizada | 218 | 99 |
| Micro, sistema y overlay web | Visible | 200 | 217 |

Con la ventana visible la diferencia queda dentro de lo que varía una medida a otra. La mejora clara es con ella minimizada, que es como suele estar durante una partida. «Antes» es una compilación release; «después», la de desarrollo, que también va optimizada.

`scripts/bench.ps1` dio, antes de estos cambios, 2,42 % de CPU en reposo y 2,46 % grabando, frente a 1,63 % y 2,33 % de la 0.6.0. Esa medida incluye WebView2 y varía de una vez a otra: repetida por hilos, SignalFrame gastaba lo mismo que la 0.6.0.

## Decisiones

- **Minimizada comprueba 10 veces por segundo si vuelve a verse.** El primer fotograma al restaurarla lo pide Windows, así que no hay espera. El cambio está en `vendor/gpui-pre-windows`, marcado como de SignalFrame.
- **Los micrófonos se releen igualmente cada 30 s**, por si un controlador no avisa. Si Windows no acepta avisar, se consulta como antes.
- **Las cámaras se siguen consultando** sólo mientras hay una abierta: Media Foundation no tiene un aviso equivalente.
- **El hilo de mezcla se queda como estaba.** Cuesta 7 millones de ciclos por segundo y dormirlo añadiría riesgo de cortes al empezar a sonar algo.

## Pendiente

- La caída intermitente de Direct2D descrita en [`PLAN-0.7.0.md`](../docs/PLAN-0.7.0.md#fallo-pendiente-de-investigar) sigue sin causa confirmada. No ha vuelto a salir.

## Criterios de aceptación

- [x] La lista de micrófonos se lee una vez y se repite tras un aviso.
- [x] Minimizar y restaurar deja la ventana al día y responde al primer clic.
- [x] `--selftest`: 0 fotogramas retrasados.
- [ ] Enchufar y quitar un micrófono con la app abierta.
- [ ] Una partida larga con la ventana minimizada.
