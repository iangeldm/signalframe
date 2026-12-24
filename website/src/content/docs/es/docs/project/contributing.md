---
title: Contribuir
description: Avisa de un fallo, propón un cambio y entiende los números de versión.
---

## Avisar de un fallo

Abre un [issue](https://github.com/iangeldm/signalframe/issues) con tu versión, tu tarjeta gráfica, qué hiciste y qué pasó. Mira antes si alguien ya lo avisó.

Las vulnerabilidades se avisan [en privado](https://github.com/iangeldm/signalframe/security). Si el problema también pasa en macOS, seguramente es de [Midulive](https://github.com/midudev/midulive).

## Enviar un cambio

1. Haz un fork del repositorio y crea una rama desde `main`: `feat/nombre-corto` o `fix/nombre-corto`.
2. [Prepara el proyecto](/es/docs/project/build-from-source).
3. Haz un solo cambio por pull request, con una prueba cuando encaje.
4. Ejecuta las comprobaciones:

   ```sh
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   python scripts/check-docs.py
   ```

5. Explica qué cambia y cómo lo probaste.

Los commits siguen [Conventional Commits](https://www.conventionalcommits.org), en inglés: con ellos se hacen las notas de cada versión.

## Números de versión

SignalFrame usa [Semantic Versioning](https://semver.org). Mientras sea `0.x`, las funciones nuevas suben el número del medio y las correcciones, el último. Cada versión se explica en el [blog](/es/blog).

## Mejorar este manual

Al final de cada página hay un enlace para editarla en GitHub. Las páginas están en `website/src/content/docs`, en inglés y en español: cambia las dos.
