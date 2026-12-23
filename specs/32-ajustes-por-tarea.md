# SPEC 32 — Ajustes por tarea y con buscador

> **Estado:** Implementado
> **Depende de:** SPEC 28
> **Fecha:** 2026-12-23
> **Objetivo:** Encontrar cualquier ajuste sin saber en qué sección está, y no ver lo que casi nadie toca.

## Alcance

**Dentro:**

- Secciones agrupadas por tarea: Directo, Imagen y sonido, Mientras juegas y Aplicación.
- Buscador en la barra lateral. Enseña los ajustes que coinciden, de todas las secciones, y se cambian ahí mismo.
- «Avanzado», plegado, en Salida: control de bitrate, perfil H.264 e intervalo de keyframes. Cerrado resume lo que hay puesto.
- Los botones del ratón pasan de General a «Atajos y ratón».
- Las filas, grupos y notas salen de las mismas piezas (`src/ui/settings/rows.rs`).

**Fuera:**

- Cambiar los ajustes guardados, sus valores o los colores.
- Rehacer los demás diálogos: los de filtros y la ventana principal se revisaron en las SPEC 30 y 31.
- Buscar los campos de dentro de un destino por separado: se encuentra el destino entero.

## Decisiones

- **La búsqueda filtra al construir las filas**, no con un índice aparte: un ajuste nuevo se encuentra sin apuntarlo en ningún sitio.
- **Sin tildes ni mayúsculas**, y con las palabras en cualquier orden.
- **Lo avanzado aparece siempre al buscar**, aunque esté plegado.
- **Los índices de las secciones no cambian:** `--settings=N` y los accesos desde otras partes siguen igual.

## Criterios de aceptación

- [x] Una búsqueda enseña ajustes de varias secciones y elegir una sección la quita.
- [x] «video», «VÍDEO» y «Vídeo» encuentran lo mismo.
- [x] Todas las secciones y destinos siguen abriéndose.
- [x] Capturas de Emisión, Salida, Atajos y ratón, y de una búsqueda.
