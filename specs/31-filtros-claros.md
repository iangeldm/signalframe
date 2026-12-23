# SPEC 31 — Filtros de audio fáciles de entender

> **Estado:** Implementado
> **Depende de:** SPEC 22
> **Fecha:** 2026-12-23
> **Objetivo:** Que cualquiera deje bien su voz sin saber de audio, viendo y oyendo lo que cambia.

## Alcance

**Dentro:**

- Lista de filtros a la izquierda, en el orden en que se aplican, y ajustes del elegido a la derecha.
- Una frase por filtro que dice para qué sirve y otra por ajuste que dice qué cambia al moverlo.
- Preajustes siempre a la vista, con el que está puesto en blanco. Se pueden deshacer.
- Nivel en vivo de la entrada, ya filtrada, también para aplicaciones y otros micrófonos.
- «Escucharme» en blanco, arriba a la derecha.
- Volver un filtro a sus valores de serie.
- Sin filtros, los tres preajustes con su explicación para empezar.

**Fuera:**

- Curva del ecualizador y medidor de reducción de cada filtro.
- Preajustes guardados por ti.

## Decisiones

- **El procesado no cambia:** mismos filtros, valores e intervalos. Los perfiles guardados suenan igual.
- **Deshacer sólo tras un preajuste,** porque es lo único que borra lo que tenías. Desaparece al tocar otra cosa.
- **Los preajustes de voz no se ofrecen al empezar** en el audio del sistema ni en el de una aplicación. Siguen en la barra.
- **El nivel sale de los vúmetros del mezclador.** Leer los picos dos veces los dejaría a medias.
- **Alto fijo:** al pasar de un filtro a otro, el diálogo no salta.
- **Colores de `DESIGN.md`, sin tocar.**

## Criterios de aceptación

- [x] Todos los filtros tienen explicación y vuelven a sus valores de serie.
- [x] Un preajuste se pone, se marca y se deshace con los filtros de antes.
- [x] El audio del sistema no ofrece «Escucharme».
- [x] Capturas de la app sin filtros y con «Voz de radio».
- [ ] Nivel en vivo con un micrófono real hablando.
