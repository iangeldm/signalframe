# SPEC 05 — Blog con las notas de cada versión

> **Estado:** Implementado
> **Depende de:** SPEC 03
> **Fecha:** 2026-12-24
> **Objetivo:** Explicar qué cambió en cada versión, una por una y en los dos idiomas.

Spec retroactivo, escrito después de implementar. Un criterio marcado se comprobó al terminar el trabajo; uno sin marcar no se ha comprobado.

## Alcance

**Dentro:**

- Lista en `/blog` y una página por versión: 0.5.0, 0.6.0, 0.7.0, 0.7.1, 0.8.0 y 0.8.1.
- Enlaces a la descarga, a los cambios del código y a las versiones anterior y siguiente.
- Etiqueta «Sin publicar» en las versiones sin descarga.
- Datos estructurados de artículo y entradas en el sitemap.

**Fuera:**

- Comentarios, RSS y artículos que no sean de una versión.

## Modelo de datos

Colección `blog` de Astro, en `src/content/blog/{en,es}/vX-Y-Z.md`:

- `version`, `title`, `summary` y `date`.
- `published`: `false` si no hay release en GitHub.
- `previous`: versión anterior con etiqueta, para el enlace de comparación.

## Plan de implementación

1. Definir la colección en `src/content.config.ts`.
2. Escribir las notas a partir de las releases, los specs y los commits.
3. Crear la lista y la página de cada versión.
4. Enlazar el blog desde la barra y el footer.

## Criterios de aceptación

- [x] Seis notas en cada idioma, de la más nueva a la más antigua.
- [x] Una nota con un campo que falta o no es válido detiene la compilación.
- [x] Ningún enlace interno roto.

## Decisiones

- **La 0.5.0 y la 0.6.0 también tienen nota,** aunque no se publicaran: explican de dónde sale la 0.7.0.
- **El número de versión hace de imagen,** en Geist Pixel, sin portadas.
