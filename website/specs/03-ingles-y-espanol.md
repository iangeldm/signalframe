# SPEC 03 — Web en inglés y español

> **Estado:** Implementado
> **Depende de:** SPEC 02
> **Fecha:** 2026-12-24
> **Objetivo:** Que cada persona vea la web en su idioma sin tener que elegirlo.

Spec retroactivo, escrito después de implementar. Un criterio marcado se comprobó al terminar el trabajo; uno sin marcar no se ha comprobado.

## Alcance

**Dentro:**

- Inglés por defecto en `/` y español en `/es`, en todas las páginas.
- En la primera página de la sesión, paso a `/es` si el navegador o la zona horaria son de habla hispana.
- Enlace para cambiar de idioma en el footer, que lleva a la misma página en el otro.
- Metadatos, `hreflang`, dirección canónica y sitemap de los dos idiomas.
- Números, fechas y textos de los scripts en el idioma de la página.

**Fuera:**

- Más idiomas.
- Traducir la captura de la app y la imagen para redes, que siguen en inglés.

## Modelo de datos

- `src/libs/i18n.ts`: `Locale`, `translator`, `localizePath` y el script de detección.
- `signalframe_i18n_init` en `sessionStorage` recuerda que ya se eligió idioma.

## Plan de implementación

1. Crear las funciones de idioma.
2. Escribir los dos textos junto al código que los usa: `tr("Download", "Descargar")`.
3. Añadir `/es`, la detección y el SEO.
4. Extenderlo a todas las rutas.

## Criterios de aceptación

- [x] Navegador en inglés y zona de Londres: se queda en inglés.
- [x] Navegador en español, o zona de Bogotá: pasa a `/es`.
- [x] Elegir «English» se respeta durante la sesión.
- [x] El buscador de funciones encuentra «cámara» escribiendo «camara».

## Decisiones

- **Misma regla que la web de xlr8,** zona horaria incluida.
- **Los dos textos van juntos,** como en la app, para que no falte una traducción.
- **Con enlace visible en el footer,** que xlr8 no tiene: la detección puede equivocarse.

## Riesgos

| Riesgo                                                                               | Mitigación                     |
| ------------------------------------------------------------------------------------ | ------------------------------ |
| Quien usa el navegador en inglés desde un país hispanohablante ve la web en español. | Enlace «English» en el footer. |
