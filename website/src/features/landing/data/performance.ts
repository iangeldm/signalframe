import { RELEASE, toMegabytes } from "@/config/release"
import { type Locale, translator } from "@/libs/i18n"

export interface Measure {
  name: string
  verdict: string
  bars: Array<{ app: string; value: number; label: string }>
}

const pair = (
  signalframe: number,
  obs: number,
  format: (n: number) => string
) => [
  { app: "SignalFrame", value: signalframe, label: format(signalframe) },
  { app: "OBS Studio 33", value: obs, label: format(obs) }
]

/** Sizes published by each project, read on 24 December 2026. */
const DOWNLOADS = [
  { app: "SignalFrame", bytes: RELEASE.zip.bytes },
  { app: "OBS Studio 33", bytes: 193_809_816 },
  { app: "Streamlabs Desktop", bytes: 336_665_112 }
]

export const COMPARED_APPS = [
  `SignalFrame ${RELEASE.version}`,
  "OBS Studio 33.0.3",
  "Streamlabs Desktop 1.22.6"
]

export function getPerformance(locale: Locale) {
  const tr = translator(locale)

  /** Measured figures: the table and its method are in the app's README. */
  const measures: Measure[] = [
    {
      name: tr("Memory", "Memoria"),
      verdict: tr("SignalFrame uses 52% less", "SignalFrame usa un 52 % menos"),
      bars: pair(372, 768, (n) => `${n} MB`)
    },
    {
      name: tr("GPU time", "Tiempo de GPU"),
      verdict: tr("SignalFrame uses 44% less", "SignalFrame usa un 44 % menos"),
      bars: pair(154, 274, (n) => `${n} ms/s`)
    },
    {
      name: tr("Threads", "Hilos"),
      verdict: tr("SignalFrame uses 11% less", "SignalFrame usa un 11 % menos"),
      bars: pair(206, 232, (n) => String(n))
    },
    {
      name: tr("CPU, one core", "CPU, un núcleo"),
      verdict: tr(
        "OBS wins: SignalFrame uses 44% more",
        "Gana OBS: SignalFrame usa un 44 % más"
      ),
      bars: pair(46, 32, (n) => `${n}${tr("%", " %")}`)
    }
  ]

  const download: Measure = {
    name: tr("Download for Windows", "Descarga para Windows"),
    verdict: tr(
      "The zip, against the installers of the other two",
      "El zip, frente a los instaladores de los otros dos"
    ),
    bars: DOWNLOADS.map(({ app, bytes }) => ({
      app,
      value: bytes,
      label: `${toMegabytes(bytes, locale)} MB`
    }))
  }

  const comparison = [
    {
      topic: tr("Made with", "Hecho con"),
      values: [
        tr("Rust, GPUI and Direct3D 11", "Rust, GPUI y Direct3D 11"),
        tr("C and C++, with Qt", "C y C++, con Qt"),
        tr("Electron and OBS", "Electron y OBS")
      ]
    },
    {
      topic: tr("Web overlays", "Overlays web"),
      values: [
        tr(
          "WebView2, included in Windows 11",
          "WebView2, incluido en Windows 11"
        ),
        tr("Its own Chromium (CEF)", "Su propio Chromium (CEF)"),
        tr("Its own Chromium", "Su propio Chromium")
      ]
    },
    {
      topic: tr("Several platforms at once", "Varias plataformas a la vez"),
      values: [
        tr("Included, sent from your PC", "Incluido, se envía desde tu PC"),
        tr(
          "With plugins such as Aitum Multistream",
          "Con plugins como Aitum Multistream"
        ),
        tr(
          "One horizontal and one vertical for free. More with Ultra, sent from its servers",
          "Una horizontal y una vertical gratis. Más con Ultra, desde sus servidores"
        )
      ]
    },
    {
      topic: tr("Runs on", "Funciona en"),
      values: [
        "Windows",
        tr("Windows, macOS and Linux", "Windows, macOS y Linux"),
        tr("Windows and macOS", "Windows y macOS")
      ]
    },
    {
      topic: tr("Price", "Precio"),
      values: [
        tr("Free", "Gratis"),
        tr("Free", "Gratis"),
        tr("Free, with a paid Ultra plan", "Gratis, con un plan Ultra de pago")
      ]
    }
  ]

  const sources = [
    {
      name: tr("SignalFrame README", "README de SignalFrame"),
      href: "https://github.com/iangeldm/signalframe#performance"
    },
    {
      name: tr("OBS 33.0.3 release", "Versión 33.0.3 de OBS"),
      href: "https://github.com/obsproject/obs-studio/releases/tag/33.0.3"
    },
    {
      name: tr(
        "Streamlabs Desktop repository",
        "Repositorio de Streamlabs Desktop"
      ),
      href: "https://github.com/streamlabs/desktop"
    },
    {
      name: tr("Streamlabs Desktop page", "Página de Streamlabs Desktop"),
      href: "https://streamlabs.com/desktop-app"
    }
  ]

  return { measures, download, comparison, sources }
}
