# SPEC 22 — Escucharte con los filtros

> **Estado:** Implementado
> **Depende de:** SPEC 14
> **Fecha:** 2026-12-23
> **Objetivo:** Oír en directo cómo queda tu voz mientras ajustas los filtros.

## Alcance

**Dentro:**

- Botón «Escucharme» en el diálogo de filtros de los micrófonos.
- Suena por la salida predeterminada de Windows, después de los filtros y del volumen.
- Funciona con el micro silenciado en el directo: se puede ajustar sin que nadie lo oiga.
- Se apaga al cerrar el diálogo, y avisa de usar auriculares.

**Fuera:**

- Elegir otra salida de audio y dejar la escucha puesta todo el directo.
- Escuchar el audio del sistema o de una aplicación: ya se oye.

## Decisiones

- **La voz no vuelve al directo.** El audio del sistema ya se captura sin el de SignalFrame. En Windows anteriores a la 2004, que no saben excluirlo, la escucha no se activa si se está capturando el sistema.
- **Se toma del mezclador, no del dispositivo.** Es exactamente lo que se emite. A cambio tiene un ligero retraso, de alrededor de una décima de segundo.
- **La salida sólo está abierta mientras se escucha.** No gasta nada el resto del tiempo.
- **Si se acumula retraso, se tira lo antiguo.** Se prefiere un salto a oírse cada vez más tarde.

## Criterios de aceptación

- [x] Se oye con los filtros puestos, también silenciado.
- [x] Lo que reproduce la app no aparece en el audio del sistema (prueba con un tono real).
- [ ] Cambiar de auriculares sigue por los nuevos (implementado, sin probar con hardware).
- [x] Cerrar el diálogo apaga la escucha.
