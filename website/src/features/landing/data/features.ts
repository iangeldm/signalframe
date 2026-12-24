import type { Translate } from "@/libs/i18n"

/** Everything here is documented in the app's README and docs/GUIDE.md. */
export const getFeatures = (tr: Translate) =>
  [
    {
      id: "stream",
      name: tr("Stream", "Emisión"),
      items: [
        [
          tr(
            "Horizontal and vertical at once",
            "Horizontal y vertical a la vez"
          ),
          tr(
            "A second 9:16 canvas with its own layout for TikTok, Instagram and YouTube Shorts.",
            "Un segundo lienzo 9:16 con su propia disposición para TikTok, Instagram y YouTube Shorts."
          )
        ],
        [
          tr(
            "Twitch and YouTube sign-in",
            "Inicio de sesión en Twitch y YouTube"
          ),
          tr(
            "The stream key sets itself. For now, YouTube needs your own Google credentials; pasting a key always works.",
            "La clave se pone sola. Por ahora, YouTube necesita tus propias credenciales de Google; pegar una clave siempre funciona."
          )
        ],
        [
          tr("Title and category", "Título y categoría"),
          tr(
            "Change them without leaving the app.",
            "Cámbialos sin salir de la app."
          )
        ],
        [
          tr("Join or leave mid-stream", "Entrar o salir a mitad del directo"),
          tr(
            "Turn a destination on and it goes live right away. Turn one off and the rest keep going.",
            "Activa un destino y empieza a emitir al momento. Apaga uno y los demás siguen."
          )
        ],
        [
          tr("Any RTMP server", "Cualquier servidor RTMP"),
          tr(
            "Add your own next to the eight built-in platforms.",
            "Añade el tuyo junto a las ocho plataformas incluidas."
          )
        ]
      ]
    },
    {
      id: "chat",
      name: tr("Chat", "Chat"),
      items: [
        [
          tr("One chat for three platforms", "Un chat para tres plataformas"),
          tr(
            "Twitch, YouTube and Kick together, with filters and search. Kick is read-only.",
            "Twitch, YouTube y Kick juntos, con filtros y búsqueda. Kick es solo de lectura."
          )
        ],
        [
          tr("Messages on stream", "Mensajes en el directo"),
          tr(
            "Put any message on screen with one click.",
            "Pon cualquier mensaje en pantalla con un clic."
          )
        ],
        [
          tr("Separate window", "Ventana aparte"),
          tr(
            "Move the chat to your second monitor.",
            "Lleva el chat a tu segundo monitor."
          )
        ],
        [
          tr("Viewers per platform", "Espectadores por plataforma"),
          tr(
            "See how many people are watching on each one.",
            "Mira cuánta gente te ve en cada una."
          )
        ]
      ]
    },
    {
      id: "game",
      name: tr("Scenes and game", "Escenas y juego"),
      items: [
        [
          tr("Game mode", "Modo juego"),
          tr(
            "With a fullscreen game in front the preview drops to 5 fps. Your stream and recording don't change.",
            "Con un juego a pantalla completa delante, la vista previa baja a 5 fps. El directo y la grabación no cambian."
          )
        ],
        [
          tr("Automatic scenes", "Escenas automáticas"),
          tr(
            "Pick a scene for each app and SignalFrame switches with you.",
            "Elige una escena para cada app y SignalFrame cambia contigo."
          )
        ],
        [
          tr("Global hotkeys", "Atajos globales"),
          tr(
            "Push to talk, scenes, mute and replay, also on the extra mouse buttons.",
            "Pulsar para hablar, escenas, silencio y repetición, también en los botones extra del ratón."
          )
        ],
        [
          tr("One-press break", "Pausa con un botón"),
          tr(
            "Switches to a break scene and mutes the mic. Press again and both come back.",
            "Cambia a una escena de pausa y silencia el micro. Pulsa otra vez y vuelven los dos."
          )
        ],
        [
          tr("Instant replay", "Repetición instantánea"),
          tr(
            "Keeps the last 5 seconds to 15 minutes, ready to save as a video.",
            "Guarda en memoria de los últimos 5 segundos a 15 minutos, listos para pasar a vídeo."
          )
        ]
      ]
    },
    {
      id: "audio",
      name: tr("Audio", "Audio"),
      items: [
        [
          tr("Filters per input", "Filtros por entrada"),
          tr(
            "Noise suppression, gate, equalizer, compressor and more. Listen while you adjust them.",
            "Supresión de ruido, puerta, ecualizador, compresor y más. Escúchate mientras los ajustas."
          )
        ],
        [
          tr("Sound per app", "Sonido por app"),
          tr(
            "Discord, the music and the game, each with its own volume and filters.",
            "Discord, la música y el juego, cada uno con su volumen y sus filtros."
          )
        ],
        [
          tr("Soundboard", "Panel de sonidos"),
          tr(
            "Your sounds with their own volume and key.",
            "Tus sonidos, con su propio volumen y tecla."
          )
        ],
        [
          tr("Lower the game while you talk", "Bajar el juego mientras hablas"),
          tr(
            "The rest of the sound ducks under your voice.",
            "El resto del sonido baja cuando se oye tu voz."
          )
        ]
      ]
    },
    {
      id: "sources",
      name: tr("Sources", "Fuentes"),
      items: [
        [
          tr("Camera without background", "Cámara sin fondo"),
          tr(
            "No green screen. It runs on the GPU with Robust Video Matting.",
            "Sin pantalla verde. Funciona en la GPU con Robust Video Matting."
          )
        ],
        [
          tr("Everything on the canvas", "Todo en el lienzo"),
          tr(
            "Screens, windows, cameras, images, video, text, countdowns, web pages and chat.",
            "Pantallas, ventanas, cámaras, imágenes, vídeo, texto, cuentas atrás, páginas web y chat."
          )
        ],
        [
          tr("Swap without redoing", "Cambiar sin rehacer"),
          tr(
            "Change the screen, camera or file of a source and keep its place and effects.",
            "Cambia la pantalla, la cámara o el archivo de una fuente y conserva su sitio y sus efectos."
          )
        ],
        [
          tr("Import from OBS", "Importar desde OBS"),
          tr(
            "Brings your active profile and scene collection, and lists anything without an equivalent.",
            "Trae tu perfil y tu colección de escenas activos, y enumera lo que no tiene equivalente."
          )
        ]
      ]
    },
    {
      id: "recording",
      name: tr("Recording and safety", "Grabación y seguridad"),
      items: [
        [
          tr("MP4 straight from the stream", "MP4 directo de la emisión"),
          tr(
            "With Same as stream there is no second encode. The file stays playable even if your PC loses power.",
            "Con «Igual que la emisión» no hay segunda codificación. El archivo se puede reproducir aunque se vaya la luz."
          )
        ],
        [
          tr("Pause into the same file", "Pausar en el mismo archivo"),
          tr(
            "Pause and resume without splitting the recording.",
            "Pausa y sigue sin partir la grabación."
          )
        ],
        [
          tr("Adaptive bitrate", "Bitrate adaptable"),
          tr(
            "Goes down when your upload struggles.",
            "Baja cuando tu subida no da más."
          )
        ],
        [
          tr("Devices that come back", "Dispositivos que vuelven"),
          tr(
            "Cameras, mics and captures recover by themselves.",
            "Las cámaras, los micros y las capturas se recuperan solos."
          )
        ],
        [
          tr("Take it to another PC", "Llévalo a otro PC"),
          tr(
            "One file with scenes, settings, images and sounds. Your keys too, if you set a password.",
            "Un archivo con escenas, ajustes, imágenes y sonidos. También tus claves, si pones una contraseña."
          )
        ]
      ]
    }
  ] as const
