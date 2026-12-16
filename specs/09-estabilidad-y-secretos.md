# SPEC 09 — Cierres inesperados, actualizaciones y claves cifradas

> **Estado:** Implementado
> **Depende de:** SPEC 08
> **Fecha:** 2026-12-16
> **Objetivo:** Eliminar cierres en codificadores y shaders, avisar de versiones nuevas y cifrar las credenciales.

Spec retroactivo, reconstruido del historial de git. Commits: 970fc24, 5944a07, ae2d5f1.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- Ciclo de vida del codificador serializado y cada shader compilado una sola vez.
- Comprobación automática de versiones; el botón abre la página de la release.
- Claves de emisión, tokens y secreto de YouTube cifrados con DPAPI.

**Fuera:**

- Que la app se actualice sola.

## Modelo de datos

Campos secretos de `config.rs` cifrados mediante `crates/platform/src/secret.rs`. Los perfiles antiguos se leen y se cifran al guardar.

## Plan de implementación

1. Corregir los cierres.
2. Quitar el instalador de macOS y activar la comprobación.
3. Cifrar y separar las pruebas de `config.rs`.

## Criterios de aceptación

- [x] Los perfiles sin cifrar se siguen leyendo.
- [ ] Sin cierres en una sesión larga (no registrado).

## Decisiones

- **Sí:** DPAPI, ligado al usuario de Windows.
- **No:** actualizador que descargue y reemplace el ejecutable.

## Riesgos

| Riesgo | Mitigación |
| --- | --- |
| Versiones anteriores no leen un perfil cifrado. | Subida de versión menor (0.6.0). |

## Lo que no está en este spec

- Que la app se actualice sola.
