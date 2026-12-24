import type { StarlightUserConfig } from "@astrojs/starlight/types"
import { AUTO_LOCALE_REDIRECT_SCRIPT } from "../libs/i18n"

const REPO_URL = "https://github.com/iangeldm/signalframe"
const COMPONENTS = "./src/features/docs/components"

const group = (label: string, es: string, pages: string[]) => ({
  label,
  translations: { es },
  items: pages.map((page) => (page ? `docs/${page}` : "docs"))
})

/** Documentation at /docs and /es/docs. The pages are in src/content/docs. */
export const starlightConfig = (site: string): StarlightUserConfig => ({
  title: "SignalFrame",
  description:
    "Manual of SignalFrame, the native Windows app to go live everywhere at once.",
  favicon: "/icon.svg",
  defaultLocale: "root",
  locales: {
    root: { label: "English", lang: "en" },
    es: { label: "Español", lang: "es" }
  },
  social: [{ icon: "github", label: "GitHub", href: REPO_URL }],
  editLink: { baseUrl: `${REPO_URL}/edit/main/website/` },
  customCss: ["./src/styles/starlight.css"],
  components: {
    Head: `${COMPONENTS}/DocsHead.astro`,
    Footer: `${COMPONENTS}/DocsFooter.astro`,
    SiteTitle: `${COMPONENTS}/DocsTitle.astro`,
    SocialIcons: "./src/components/GitHubStars.astro",
    ThemeProvider: `${COMPONENTS}/DarkTheme.astro`,
    ThemeSelect: `${COMPONENTS}/NoThemeSelect.astro`
  },
  expressiveCode: {
    themes: ["github-dark-default"],
    styleOverrides: {
      borderRadius: "6px",
      borderColor: "#242424",
      codeBackground: "#0c0c0c"
    }
  },
  head: [
    { tag: "script", content: AUTO_LOCALE_REDIRECT_SCRIPT },
    {
      tag: "meta",
      attrs: { property: "og:image", content: `${site}/opengraph-image.png` }
    },
    // Same rule as BaseHead: the local fallback must not be indexed.
    ...(site.startsWith("http://localhost")
      ? [
          {
            tag: "meta" as const,
            attrs: { name: "robots", content: "noindex, nofollow" }
          }
        ]
      : [])
  ],
  sidebar: [
    group("Getting started", "Primeros pasos", [
      "",
      "getting-started/installation",
      "getting-started/first-stream",
      "getting-started/import-from-obs"
    ]),
    group("Streaming", "Emitir", [
      "streaming/destinations",
      "streaming/twitch",
      "streaming/youtube",
      "streaming/vertical-canvas",
      "streaming/staying-live"
    ]),
    group("Scenes and sources", "Escenas y fuentes", [
      "scenes/scenes",
      "scenes/sources",
      "scenes/effects"
    ]),
    group("Audio", "Audio", [
      "audio/mixer",
      "audio/filters",
      "audio/soundboard"
    ]),
    group("Chat", "Chat", ["chat/chat-panel", "chat/chat-on-stream"]),
    group("While you play", "Mientras juegas", [
      "gaming/game-mode",
      "gaming/hotkeys",
      "gaming/instant-replay"
    ]),
    group("Recording", "Grabación", ["recording/recording"]),
    group("Reference", "Referencia", [
      "reference/settings",
      "reference/shortcuts",
      "reference/files-and-backups",
      "reference/performance",
      "reference/troubleshooting"
    ]),
    group("Project", "Proyecto", [
      "project/build-from-source",
      "project/architecture",
      "project/contributing",
      "project/credits"
    ])
  ]
})
