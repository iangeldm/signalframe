export type Locale = "en" | "es"

export const LOCALES: readonly Locale[] = ["en", "es"]

export function getLocale(pathname: string): Locale {
  return /^\/es(\/|$)/.test(pathname) ? "es" : "en"
}

export const localeHome = (locale: Locale) => (locale === "es" ? "/es" : "/")

/** The same page in another language: /docs/chat and /es/docs/chat. */
export function localizePath(pathname: string, locale: Locale) {
  const path = pathname.replace(/^\/es(?=\/|$)/, "").replace(/\/$/, "")
  return locale === "es" ? `/es${path}` : path || "/"
}

/** Both languages go next to the code that uses them, as in the app. */
export type Translate = <T>(en: T, es: T) => T

export const translator =
  (locale: Locale): Translate =>
  (en, es) =>
    locale === "es" ? es : en

/**
 * Inline script for <head>. The first page of a session goes to its
 * version under /es when the browser or the time zone is Spanish-speaking. Choosing
 * a language afterwards always wins. Same rule as the xlr8 website.
 */
export const AUTO_LOCALE_REDIRECT_SCRIPT = `(function () {
  try {
    var key = "signalframe_i18n_init", path = location.pathname
    var seen = sessionStorage.getItem(key)
    sessionStorage.setItem(key, "1")
    if (seen || /^\\/es(\\/|$)/.test(path)) return
    var languages = navigator.languages && navigator.languages.length
      ? navigator.languages : [navigator.language || ""]
    var spanish = languages.some(function (l) { return /^es\\b/i.test(l) })
    var zone = Intl.DateTimeFormat().resolvedOptions().timeZone || ""
    var zones = /^(Europe\\/Madrid|Atlantic\\/Canary|Africa\\/Ceuta|America\\/(Mexico_City|Cancun|Merida|Monterrey|Matamoros|Chihuahua|Ciudad_Juarez|Ojinaga|Mazatlan|Bahia_Banderas|Hermosillo|Tijuana|Bogota|Lima|Santiago|Punta_Arenas|Argentina\\/|Buenos_Aires|Caracas|La_Paz|Asuncion|Montevideo|Guayaquil|Guatemala|Tegucigalpa|El_Salvador|Managua|Costa_Rica|Panama|Havana|Santo_Domingo|Puerto_Rico)|Pacific\\/(Easter|Galapagos))/
    if (spanish || zones.test(zone)) location.replace("/es" + (path === "/" ? "" : path) + location.search + location.hash)
  } catch (e) {}
})()`
