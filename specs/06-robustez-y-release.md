# SPEC 06 — Recuperación ante fallos de GPU y audio, y build de release

> **Estado:** Implementado
> **Depende de:** SPEC 05
> **Fecha:** 2026-12-09
> **Objetivo:** Seguir emitiendo tras perder la GPU o cambiar la salida de audio, y verificar el paquete de release.

Spec retroactivo, reconstruido del historial de git. Commits: 199abb7, 9cf5071.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- Reconstrucción del compositor y de las capturas al perder el dispositivo.
- `--selftest --lose-gpu-at N` para ensayarlo.
- Reinicio del audio del sistema al cambiar la salida predeterminada.
- `package.ps1 -Local` para paquetes de prueba.

**Fuera:**

- Prueba de larga duración y detección de dispositivos por notificaciones.

## Modelo de datos

Sin datos nuevos.

## Plan de implementación

1. Detectar la pérdida del dispositivo y reconstruir.
2. Seguir la salida de audio.
3. Comprobar el build de release y el zip.

## Criterios de aceptación

- [x] Con pérdida simulada el MP4 decodifica sin errores.
- [x] El build de release arranca sin consola y pasa el selftest.
- [ ] Probado con un TDR real.
- [ ] Probado cambiando la salida de audio en vivo.

## Decisiones

- **Sí:** simular la pérdida en vez de resetear la GPU del sistema.

## Lo que no está en este spec

- Prueba de larga duración y detección de dispositivos por notificaciones.
