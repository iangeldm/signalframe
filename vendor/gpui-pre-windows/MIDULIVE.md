# gpui-pre-windows 0.3.12 parcheado

Copia de `gpui-pre-windows` 0.3.12 (crates.io) con un cambio: `PaintSurface` se dibuja
(en el original `draw_surfaces` no hacía nada). Es el `paint_surface` de macOS para Windows:
el preview de Midulive se pinta sin copiarlo a la CPU.

Archivos tocados: `src/shared_surfaces.rs` (nuevo), `src/directx_renderer.rs` (campo
`surfaces`, `begin_frame` en `render`, `draw_surfaces`, y recreación tras perder el
dispositivo) y `src/gpui_windows.rs` (`mod shared_surfaces`). En `vendor/gpui-pre`:
`SharedSurface`, `SHARED_SURFACE_FAILED` (`scene.rs`) y `Window::paint_surface` para Windows
(`window.rs`).

- La textura es NV12 de rango completo BT.601, creada por Midulive con
  `D3D11_RESOURCE_MISC_SHARED` en otro dispositivo del mismo adaptador. Se abre con
  `OpenSharedResource` (caché por id, se suelta tras 60 frames sin usarse) y se dibuja con
  un shader propio compilado con `D3DCompile` al crear el renderer (sin tocar
  `shaders.hlsl` ni `build.rs`). Usa los registros `b2`, `t2`/`t3` y `s1`, que GPUI no usa.
- Sin keyed mutex: el compositor publica el frame después de esperar a la GPU, y el pool de
  Midulive no reutiliza una textura mientras alguien retiene su `keep_alive`. El renderer
  lo retiene hasta el frame siguiente, para que la GPU haya terminado de leerla.
- Si no puede abrir una textura (p. ej. GPUI va en otro adaptador), activa
  `SHARED_SURFACE_FAILED` y Midulive vuelve a pintar el preview como imagen.

Medido con el perfil de demostración (`--selftest --demo-config`, cámara 720p, 30 fps):
CPU de la app 25,3 % → 11,6 %.
