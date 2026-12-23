# SPEC 28 — Llevarse todo a otro PC

> **Estado:** Implementado
> **Depende de:** SPEC 23, SPEC 24, SPEC 26, SPEC 27
> **Fecha:** 2026-12-23
> **Objetivo:** Dejar SignalFrame igual en otro ordenador con un solo archivo.

## Alcance

**Dentro:**

- En Ajustes → General, «Exportar…» guarda un `.sfpack` e «Importar…» lo aplica.
- Lleva ajustes, escenas, orden, atajos, filtros, imágenes, vídeos, sonidos y páginas web locales.
- Con contraseña lleva también las claves de emisión y las sesiones de Twitch y YouTube.
- Antes de importar enseña lo que trae y las páginas que abrirá. Después lista lo que haya que revisar.

**Fuera:**

- Sincronizar dos equipos.
- Grabaciones y registros.
- La copia `.json` de siempre, que sigue igual.

## Decisiones

- **Es un ZIP.** Los archivos van sin comprimir: así un paquete no puede ocupar al extraerse más de lo que pesa.
- **La contraseña cifra toda la configuración**, no sólo las claves: las direcciones de las alertas suelen llevar un token. Las imágenes, los vídeos y los sonidos no se cifran. Argon2id (64 MB, 3 pasadas) y XChaCha20-Poly1305.
- **Sin contraseña no sale ninguna clave ni sesión**, y el diálogo avisa de las direcciones.
- **De una página local sólo van los archivos que nombra** y que están en su carpeta. Meter la carpeta entera podría llevarse la de Descargas.
- **Cámaras y micrófonos se buscan por nombre; las pantallas, por resolución.** Lo que no se encuentra sale en la lista.
- **Se conservan las cuentas ya conectadas** en el PC que importa, y las claves de los mismos destinos si el paquete no las trae.
- **Un paquete ajeno no es de fiar:** se rechazan los nombres que salgan de la carpeta, se quitan las rutas de red (enviarían las credenciales de Windows a otro servidor) y si algo falla no queda nada extraído.
- **Cada importación usa una carpeta nueva** en `%APPDATA%\SignalFrame\imported`. Las anteriores se quedan, porque la copia de la configuración previa las necesita.

## Criterios de aceptación

- [x] Exportar e importar en otra carpeta devuelve las mismas escenas, ajustes, claves y archivos.
- [x] Con una contraseña incorrecta no se lee ni se cambia nada.
- [x] Sin contraseña, ninguna clave ni token de sesión aparece en el paquete.
- [x] Nombres con `..`, unidades, nombres reservados y bombas de compresión se rechazan sin dejar restos.
- [ ] Importar en un segundo PC real, con otra cámara y otro usuario de Windows.
