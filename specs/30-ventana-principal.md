# SPEC 30 — Ventana principal más clara

> **Estado:** Implementado
> **Depende de:** SPEC 21
> **Fecha:** 2026-12-23
> **Objetivo:** Que se vea de un vistazo qué es lo importante y qué falta por configurar, sin cambiar colores ni quitar nada.

## Alcance

**Dentro:**

- **Controles:** rojo para emitir, blanco para grabar y contorno para lo demás. Una línea separa el directo de la grabación. «Repetición» pasa a blanco cuando está en marcha.
- **Avisos que llevan a la solución:** «Configura un destino para emitir» abre Ajustes, y pulsar un destino abre Ajustes con ese destino desplegado.
- **Escena vacía:** el panel Fuentes dice qué hacer y ofrece «Añadir fuente».
- **Destinos apagados legibles:** se atenúa sólo el logo.
- **La barra de desplazamiento ya no tapa** los botones ni los interruptores del borde derecho.
- «Renombrar escena» se abre con el cursor en el campo.

**Fuera:**

- Cambiar los colores, el tamaño de los paneles o el orden de las columnas.

## Decisiones

- **El botón Ajustes de Controles pasa a ser un icono** junto a la transición. El hueco lo aprovecha la separación entre directo y grabación. Sigue también en la barra superior y en Ctrl+,.
- **Un botón deshabilitado se ve en contorno**, no en blanco apagado: «Pausar» no se leía.
- **El interruptor de un destino no cambia:** sólo abre Ajustes el resto de la fila.

## Criterios de aceptación

- [x] Pulsar un destino y el aviso de «sin destinos» abre Ajustes.
- [x] Una escena sin fuentes ofrece añadir la primera.
- [x] Capturas con destinos apagados y encendidos, y con una escena vacía.
