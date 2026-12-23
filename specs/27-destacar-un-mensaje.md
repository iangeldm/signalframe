# SPEC 27 — Destacar un mensaje del chat

> **Estado:** Implementado
> **Depende de:** SPEC 24, SPEC 26
> **Fecha:** 2026-12-23
> **Objetivo:** Poner un mensaje en el directo a propósito, nunca por un clic suelto, y con el aspecto de cada canal.

## Alcance

**Dentro:**

- Icono siempre visible junto a cada mensaje: lo pone en el directo o lo quita. El resto de la fila ya no hace nada.
- Estilo propio de la fuente «Chat individual»: letra, tamaño, colores del texto, del autor y del fondo, opacidad, radio y logo de la plataforma.
- Tiempo opcional para que se quite solo, de 1 a 600 segundos.
- «Ver ejemplo» enseña un mensaje inventado en el preview mientras se cambia el estilo.

**Fuera:**

- Cola de mensajes destacados.
- Un estilo distinto por plataforma.

## Decisiones

- **Conserva nombre, foto y emojis.** Sin foto, un círculo con la inicial.
- **Un Super Chat mantiene sus colores**, sea cual sea el estilo.
- **El tiempo es el de la fuente de la escena activa** cuando se pone el mensaje. Cambiarlo no afecta al que ya se ve.
- **El ejemplo no se puede pedir en directo** y se quita al empezar a emitir, a grabar o a guardar repeticiones.
- **Las fuentes ya creadas se ven igual**, salvo por el logo, que sale activado.
- **El atajo «Quitar el mensaje destacado» también desmarca la fila del chat.** Antes se quedaba marcada.

## Criterios de aceptación

- [x] Un clic en el texto o en el logo no pone nada en el directo; en el icono, sí.
- [x] Con tiempo, el mensaje se quita solo y la fila deja de estar marcada.
- [x] Un perfil anterior carga la fuente con el estilo por defecto.
- [x] La tarjeta se dibuja con las cuatro letras y con el logo o sin él.
- [ ] Foto del autor en Twitch, YouTube y Kick en un directo real.
