# SPEC 06 — Manual con Starlight

> **Estado:** Implementado
> **Depende de:** SPEC 03, SPEC 04
> **Fecha:** 2026-12-24
> **Objetivo:** Reunir en la web un manual de todo lo que hace SignalFrame y cómo se usa.

Spec retroactivo, escrito después de implementar. Un criterio marcado se comprobó al terminar el trabajo; uno sin marcar no se ha comprobado.

## Alcance

**Dentro:**

- 30 páginas por idioma en `/docs` y `/es/docs`: primeros pasos, emitir, escenas y fuentes, audio, chat, juego, grabación, referencia y proyecto.
- Buscador, índice de cada página, y enlace para editarla en GitHub.
- Colores y fuentes de la app, siempre en oscuro.
- Los enlaces entre páginas se comprueban con `scripts/check-docs.py`.

**Fuera:**

- Capturas de cada función: solo está la de la ventana principal.
- Retirar `docs/GUIDE.md`, que sigue para quien lee el repositorio.

## Modelo de datos

- Colección `docs` de Starlight, en `src/content/docs/docs` y `src/content/docs/es/docs`, con los mismos nombres de archivo.
- `src/config/starlight.ts`: menú lateral, idiomas y componentes propios.

## Plan de implementación

1. Integrar Starlight con la paleta y la barra de la web.
2. Escribir el manual en inglés desde la guía, el código y los textos de la app.
3. Escribirlo en español con los nombres que usa la app en ese idioma.
4. Enlazarlo desde la barra, el footer y la sección de funciones.
5. Corregir en el README y la guía lo que no coincidía con el código.

## Criterios de aceptación

- [x] Las 60 páginas se generan y ningún enlace ni ancla está roto.
- [x] El buscador encuentra «replay».
- [x] Se lee bien en móvil y en escritorio.
- [ ] Cada paso repetido a mano en la app publicada.

## Decisiones

- **El código manda sobre la guía:** esta decía que grabar no usa una segunda codificación, y solo es cierto con «Igual que la emisión».
- **Sin tema claro,** como la app.
- **El selector de idioma de Starlight se mantiene,** además de la detección.

## Riesgos

| Riesgo                                                | Mitigación                                    |
| ----------------------------------------------------- | --------------------------------------------- |
| El manual y `docs/GUIDE.md` se separan con el tiempo. | El README de la web recuerda cambiar los dos. |
