import { SITE } from "@/config/site"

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

export function webSiteLd() {
  return {
    "@context": "https://schema.org",
    "@type": "WebSite",
    "@id": `${SITE_URL}#website`,
    url: SITE_URL,
    name: SITE.info.name,
    description: SITE.seo.description,
    inLanguage: SITE.seo.locale,
    publisher: { "@id": `${SITE_URL}#organization` }
  }
}
