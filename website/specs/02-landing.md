# SPEC 02 — Landing con hero 3D y comparativa

> **Estado:** Implementado
> **Depende de:** SPEC 01
> **Fecha:** 2026-12-24
> **Objetivo:** Presentar SignalFrame con el aspecto de la app, datos reales y su descarga.

Spec retroactivo, escrito después de implementar. Un criterio marcado se comprobó al terminar el trabajo; uno sin marcar no se ha comprobado.

## Alcance

**Dentro:**

- Hero con un muro de píxeles 3D que pasa de espera a directo al mantener pulsado el botón.
- Secciones: la app, destinos, rendimiento, funciones, créditos y descarga.
- Demo de destinos con los límites de bitrate que aplica la app.
- Comparación medida con OBS Studio y datos publicados de Streamlabs Desktop.
- Descarga de la última versión, con tamaño y SHA-256.
- Créditos a Midulive y midudev, con enlace a midu.live.
- Firma «Developed by Verlun» en el footer y en los README.
- Fuentes Geist y Geist Pixel servidas desde la propia web.

**Fuera:**

- Medir la CPU y la memoria de Streamlabs.
- Versiones de la app para otros sistemas: solo hay Windows.

## Modelo de datos

- `src/config/release.ts`: versión, fecha, archivo, tamaño y SHA-256. De ahí salen todos los enlaces de descarga.
- `src/features/landing/data/`: plataformas, medidas, comparación y funciones.

## Plan de implementación

1. Hero, con su imagen fija para cuando no hay WebGL.
2. Secciones y datos.
3. Barra, footer y firma.
4. Revisión en escritorio, tableta y móvil.

## Criterios de aceptación

- [x] El hero responde al ratón, al teclado y a los lectores que solo envían un clic; una pulsación corta no hace nada.
- [x] Sin WebGL se ve la imagen fija, y se respeta el movimiento reducido.
- [x] Sin desbordamiento horizontal de 340 a 1440 px.
- [x] Los límites de la demo coinciden con los de `src/config.rs`.
- [ ] Probada en Firefox y Safari.

## Decisiones

- **Se dice dónde gana OBS:** usa menos CPU, y está en la gráfica.
- **Streamlabs va sin cifras de consumo:** solo había datos contradictorios de blogs, y la página lo explica.
- **Rojo solo para lo importante,** como en la app: descargar y emitir.
- **Los créditos son el único bloque blanco,** para que no pasen desapercibidos.

## Riesgos

| Riesgo                                              | Mitigación                                                    |
| --------------------------------------------------- | ------------------------------------------------------------- |
| La versión de la descarga queda anticuada.          | Está en un solo archivo y el README explica cuándo cambiarlo. |
| Las medidas son de una versión anterior a la 0.7.0. | La página lo indica junto al equipo y al método.              |
