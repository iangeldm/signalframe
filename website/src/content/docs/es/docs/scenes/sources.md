---
title: Fuentes
description: Todos los tipos de fuente y cómo colocarlos en el lienzo.
---

## Tipos

| Fuente               | Qué muestra                                    |
| -------------------- | ---------------------------------------------- |
| Pantalla             | Un monitor entero                              |
| Ventana              | Una sola ventana, aunque otra la tape          |
| Dispositivo de vídeo | Una webcam o una capturadora                   |
| Imagen               | Una imagen de tu PC                            |
| Vídeo                | Un archivo de vídeo, con su sonido             |
| Color                | Un color liso                                  |
| Texto                | Un texto que escribes                          |
| Cuenta atrás         | El tiempo que falta, por ejemplo, para empezar |
| Navegador            | Una página web: alertas, overlays, widgets     |
| Chat                 | Los últimos mensajes de tus chats              |
| Chat individual      | El mensaje que elijas destacar                 |
| Alertas de Twitch    | Suscripciones y regalos, solo en Twitch        |

## Colocarlas

- **Arrastra** para mover y tira de una esquina para cambiar el tamaño. Se ajustan a los bordes y al centro.
- **`Shift`** al cambiar el tamaño: proporciones libres.
- **Flechas**: pasos pequeños.
- **El orden de la lista** decide cuál queda delante.
- **Bloquear posición** en las que no quieras mover. Los clics atraviesan las fuentes bloqueadas, muy útil con un overlay a pantalla completa.

Arrastrar dentro de la fuente seleccionada la mueve aunque otra la tape. Un clic sin arrastrar selecciona la de delante.

## Cambiar lo que muestran

Abre las propiedades con un doble clic, o con el icono de controles, y elige otra pantalla, ventana, dispositivo o archivo. La posición, el tamaño, el recorte y los efectos se quedan como estaban. Sirve también para una ventana capturada que se cerró.

## Navegador

Acepta cualquier dirección `http` o `https`, o un archivo HTML local con **Archivo…**. El fondo es transparente, puedes añadir tu propio CSS y va de 10 a 60 fps.

- Solo funciona mientras se ve en alguna escena.
- Su sonido va a la mezcla, en un canal que comparten todas las páginas. Para dejar una fuera, activa **Silenciar audio** en sus propiedades.
- **Reducir FPS si no hay cambios** ahorra trabajo en páginas que casi no se mueven. No lo uses con alertas: puede retrasar o perder cambios breves.

:::tip[Consejo]
Un overlay web con animación constante suele ser lo que más CPU usa en una escena. Si necesitas ahorrar, empieza por ahí.
:::
