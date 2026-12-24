import { RELEASE } from "@/config/release"
import { SEO_TEXT, SITE } from "@/config/site"
import type { Locale } from "@/libs/i18n"

const SITE_URL = SITE.seo.url

export function organizationLd() {
  return {
    "@context": "https://schema.org",
    "@type": "Organization",
    "@id": `${SITE_URL}#organization`,
    name: SITE.info.name,
    url: SITE_URL,
    logo: new URL(SITE.seo.logo, SITE_URL).href,
    image: new URL(SITE.seo.image, SITE_URL).href,
    description: SITE.seo.description,
    slogan: SITE.info.slogan,
    foundingDate: String(SITE.info.founded),
    founder: SITE.info.founders.map((f) => ({
      "@type": "Person",
      name: f.name
    })),
    sameAs: Object.values(SITE.social).filter((url) => url !== null)
  }
}

export function webSiteLd(locale: Locale) {
  return {
    "@context": "https://schema.org",
    "@type": "WebSite",
    "@id": `${SITE_URL}#website`,
    url: SITE_URL,
    name: SITE.info.name,
    description: SEO_TEXT[locale].description,
    inLanguage: locale,
    publisher: { "@id": `${SITE_URL}#organization` }
  }
}

export function softwareLd(locale: Locale) {
  return {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    "@id": `${SITE_URL}#software`,
    name: SITE.info.name,
    url: SITE_URL,
    description: SEO_TEXT[locale].description,
    applicationCategory: "MultimediaApplication",
    operatingSystem: "Windows 10 (version 2004) or Windows 11, 64-bit",
    inLanguage: ["en", "es"],
    softwareVersion: RELEASE.version,
    downloadUrl: RELEASE.zip.url,
    releaseNotes: RELEASE.notesUrl,
    license: "https://www.gnu.org/licenses/gpl-3.0.html",
    isAccessibleForFree: true,
    isBasedOn: "https://github.com/midudev/midulive",
    offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
    author: { "@id": `${SITE_URL}#organization` }
  }
}

interface PostData {
  title: string
  summary: string
  date: Date
  path: string
  locale: Locale
}

export function blogPostingLd(post: PostData) {
  const url = new URL(post.path, SITE_URL).href

  return {
    "@context": "https://schema.org",
    "@type": "BlogPosting",
    "@id": `${url}#post`,
    url,
    headline: post.title,
    description: post.summary,
    datePublished: post.date.toISOString(),
    inLanguage: post.locale,
    image: new URL(SITE.seo.image, SITE_URL).href,
    author: { "@type": "Person", name: SITE.info.author },
    publisher: { "@id": `${SITE_URL}#organization` },
    about: { "@id": `${SITE_URL}#software` }
  }
}
