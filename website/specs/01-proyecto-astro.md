# SPEC 01 — Proyecto Astro de la web

> **Estado:** Implementado
> **Depende de:** —
> **Fecha:** 2026-12-24
> **Objetivo:** Sustituir la web estática por un proyecto Astro con la identidad de la app.

Spec retroactivo, escrito después de implementar. Un criterio marcado se comprobó al terminar el trabajo; uno sin marcar no se ha comprobado.

## Alcance

**Dentro:**

- Proyecto en `website/` con Astro, Tailwind CSS 4, GSAP y Three.js, con TypeScript estricto, ESLint y Prettier.
- Paleta de la app en `src/styles/global.css`.
- Identidad en `src/config/site.ts`, metadatos, datos estructurados, sitemap, robots y manifest.
- CI propia en `.github/workflows/website.yml` y dependencias al día con Dependabot.
- Retirada de `web/`, la web anterior.

**Fuera:**

- El contenido de la página (SPEC 02).

## Modelo de datos

`SITE` reúne nombre, enlaces, navegación y SEO. Lo que no aplica queda en `null` y no se escribe en la página.

## Plan de implementación

1. Crear el proyecto y sus comprobaciones.
2. Añadir paleta, `SITE` y SEO.
3. Configurar la CI y retirar `web/`.

## Criterios de aceptación

- [x] `pnpm check`, `pnpm eslint`, `pnpm prettier:check` y `pnpm build` terminan sin errores.
- [x] Sin dominio configurado, la web se marca como `noindex`.
- [x] Desplegada en Vercel con su dominio.

## Decisiones

- **Sí:** el dominio se lee del despliegue o de `SITE_URL`, sin escribirlo en el código.
- **Sí:** TypeScript por debajo de 7 hasta que `typescript-eslint` lo admita.
