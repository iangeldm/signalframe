# SPEC 24 — Chat de Kick y filtros

> **Estado:** Implementado
> **Depende de:** ninguno
> **Fecha:** 2026-12-23
> **Objetivo:** Leer los tres chats en un solo sitio y encontrar en él lo que importa.

## Alcance

**Dentro:**

- Chat de Kick, sin cuenta y sólo lectura: basta escribir el canal en Ajustes → Emisión → Kick.
- Emoticonos, rangos, color del nombre, suscripciones, regalos y canales que traen a su público.
- Mensajes borrados, expulsiones y vaciado del chat: quitan también lo que esté en el directo.
- Fuente «Chat»: se puede elegir sólo Kick, y «Todos» lo incluye.
- Filtros del panel: plataforma, moderadores y VIP, suscriptores, menciones, y búsqueda por texto o nombre.

**Fuera:**

- Escribir o moderar en Kick: exige una cuenta y su API oficial necesita un servidor propio.
- TikTok, Instagram, Facebook y X: no ofrecen una forma razonable de leer el chat.

## Decisiones

- **Se usa la conexión de la web de Kick.** No es oficial y puede cambiar sin aviso; los ajustes lo dicen.
- **La clave de la conexión se pide cada vez.** La que circula por internet ya no funciona.
- **El nombre se busca tal cual y, si no existe, con guion:** la dirección de `Ana_Dev` puede ser `ana_dev` o `ana-dev`.
- **Un fallo de Kick se queda en Kick.** Se ve en el panel y se reintenta con esperas de hasta un minuto.
- **WebSocket propio y mínimo** sobre el TLS que ya usa la app, sin dependencias nuevas. Mensajes de 1 MB como máximo.
- **Los filtros sólo cambian lo que ve quien emite.** El directo y las fuentes «Chat» no se enteran.
- **Los errores se ven siempre**, también con filtros.
- **Cada panel tiene su filtro y su desplazamiento**, como base de la ventana aparte (SPEC 26).
- **Los perfiles guardados siguen valiendo:** «Ambos» pasa a llamarse «Todos» sin cambiar en el archivo.

## Criterios de aceptación

- [x] Con un canal de Kick en directo llegan mensajes con sus emoticonos, sin iniciar sesión.
- [x] Una expulsión marca sus mensajes y los quita de la fuente «Chat».
- [x] «@canal» cuenta como mención y «@canal_fan» no.
- [x] Lo que llega con un filtro puesto también se filtra.
- [x] Sin resultados se explica y se pueden quitar los filtros con un clic.
- [ ] Suscripciones y regalos reales de Kick: no apareció ninguno al probar; su forma sale de su web.
