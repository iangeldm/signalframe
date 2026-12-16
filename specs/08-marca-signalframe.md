# SPEC 08 — Cambio de nombre y marca a SignalFrame

> **Estado:** Implementado
> **Depende de:** SPEC 07
> **Fecha:** 2026-12-15
> **Objetivo:** Publicar el fork con nombre, logo y web propios, respetando los términos del original.

Spec retroactivo, reconstruido del historial de git. Commits: 58d5ba7, 69cd0df, c0f9c3c, 572c403, 0c1cc18, c1974cc, 4199238.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- Renombrado de crates, ejecutable, variables de entorno, carpetas y workflow.
- Atribución «Based on Midulive by midudev» en Acerca de y README.
- Logo en todos los formatos con `scripts/make-brand.py`.
- Web con la nueva marca.
- Documento de versionado y versión 0.5.0.

**Fuera:**

- Publicar la 0.5.0.

## Modelo de datos

Las carpetas de datos y registros pasan a `SignalFrame`.

## Plan de implementación

1. Renombrar.
2. Añadir la atribución.
3. Crear la marca y aplicarla.
4. Documentar versiones y fijar 0.5.0.

## Criterios de aceptación

- [x] La app no usa el nombre ni el icono de Midulive salvo para atribuir el origen.
- [x] Se conservan los avisos de copyright originales.

## Decisiones

- **Sí:** cumplir `NOTICE.md` (GPL-3.0 con términos 7b, 7c y 7e).

## Lo que no está en este spec

- Publicar la 0.5.0.
