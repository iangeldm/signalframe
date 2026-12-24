/** Identity and global SEO configuration of the site. */

export interface Service {
  id: string
  eyebrow: string
  h3: string
  body: string
  items: string[]
}

export interface FaqItem {
  q: string
  a: string
}

const SITE_URL = (import.meta.env.SITE ?? "http://localhost:4321").replace(
  /\/$/,
  ""
)

const DESCRIPTION =
  "A native Windows app to stream to YouTube, Twitch, Kick, TikTok, Instagram and X at the same time. One hardware encode, light on your PC."

const DESCRIPTION_ES =
  "App nativa para Windows que emite en YouTube, Twitch, Kick, TikTok, Instagram y X a la vez. Una sola codificación por hardware, ligera para tu PC."

/**
 * Single source for the data that describes the site. Fields that don't apply
 * stay as null: whatever reads them must skip the tag or property.
 */
export const SITE = {
  name: "SignalFrame",
  description: DESCRIPTION,
  locale: "en",

  info: {
    name: "SignalFrame",
    legalName: "SignalFrame",
    description: DESCRIPTION,
    slogan: "Go live everywhere at once",
    founded: 2026 as number | null,
    founders: [{ name: "Angel De La Torre", role: null as string | null }],
    teams: null as Array<{ name: string; lead: string }> | null,
    author: "Angel De La Torre"
  },

  site: {
    url: SITE_URL,
    locale: "en-US",
    lang: "en",
    timezone: "America/Bogota",
    currency: null as string | null
  },

  location: {
    address: null as string | null,
    city: null as string | null,
    state: null as string | null,
    country: null as string | null,
    countryCode: null as string | null,
    postalCode: null as string | null,
    timezone: "America/Bogota",
    display: null as string | null
  },

  contact: {
    email: null as string | null,
    countryCode: null as string | null,
    phone: null as string | null,
    phoneDisplay: () => null as string | null,
    whatsapp: () => null as string | null,
    landline: null as string | null
  },

  whatsAppMessage: {
    general: null as string | null,
    service: (_service: string) => null as string | null,
    appointment: null as string | null
  },

  social: {
    instagram: null as string | null,
    linkedin: null as string | null,
    x: null as string | null,
    github: "https://github.com/iangeldm/signalframe",
    tiktok: null as string | null,
    youtube: null as string | null
  },

  businessHours: null as Array<{
    day: string
    open: string | null
    close: string | null
  }> | null,

  legal: null as Array<{
    slug: string
    title: string
    updatedAt: string
  }> | null,

  navigation: {
    main: [
      { name: "Destinations", nameEs: "Destinos", href: "#destinations" },
      { name: "Performance", nameEs: "Rendimiento", href: "#performance" },
      { name: "Features", nameEs: "Funciones", href: "#features" },
      { name: "Credits", nameEs: "Créditos", href: "#credits" }
    ],
    pages: [
      { name: "Docs", href: "/docs" },
      { name: "Blog", href: "/blog" }
    ],
    cta: { label: "Download", labelEs: "Descargar", href: "#download" }
  },

  stats: null as Array<{
    value: string
    label: string
    sublabel: string
  }> | null,

  seo: {
    title: "SignalFrame — Go live everywhere at once",
    description: DESCRIPTION,
    keywords: [
      "live streaming",
      "multistream",
      "streaming software",
      "OBS alternative",
      "Windows",
      "Rust",
      "YouTube",
      "Twitch",
      "Kick",
      "TikTok",
      "vertical streaming",
      "open source"
    ],

    author: "Angel De La Torre",
    creator: "Angel De La Torre",
    publisher: "SignalFrame",

    url: SITE_URL,
    locale: "en-US",
    lang: "en",
    currency: null as string | null,
    contactRegion: null as string | null,
    languages: ["English", "Spanish"],
    locales: [
      { hreflang: "en", default: true },
      { hreflang: "es", default: false }
    ] as const,
    geo: {
      region: null as string | null,
      latitude: null as number | null,
      longitude: null as number | null
    },

    image: "/opengraph-image.png",
    imageAlt: "SignalFrame logo with the text: Go live everywhere at once",
    imageWidth: 1200,
    imageHeight: 630,
    logo: "/icon.svg",

    ogType: "website" as "website" | "article",
    twitterAuthor: "@iangeldm" as string | null,
    twitterHandle: null as string | null,
    twitterCard: "summary_large_image" as
      "summary" | "summary_large_image" | "app" | "player",
    /** The local fallback must not be indexed: the deploy sets the domain. */
    noindex: SITE_URL === "http://localhost:4321",

    category: "technology",
    classification: "Multimedia software",
    priceRange: null as string | null,

    themeColor: { light: "#000000", dark: "#000000" },
    manifestCategories: ["entertainment", "multimedia", "utilities"],

    areaServed: null as Array<{ type: string; name: string }> | null
  }
} as const

export const SERVICES: Service[] = []

export const FAQ_ITEMS: FaqItem[] = []

export function whatsAppMessage(message: string) {
  const phone = SITE.contact.whatsapp()

  return phone
    ? `https://wa.me/${phone}?text=${encodeURIComponent(message)}`
    : null
}

/** Texts of <head> and JSON-LD that change with the language. */
export const SEO_TEXT = {
  en: {
    ogLocale: "en_US",
    title: SITE.seo.title,
    description: SITE.seo.description
  },
  es: {
    ogLocale: "es_ES",
    title: "SignalFrame — Emite en todas partes a la vez",
    description: DESCRIPTION_ES
  }
} as const
