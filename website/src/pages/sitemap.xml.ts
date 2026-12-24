import type { APIRoute } from "astro"
import { getCollection } from "astro:content"
import { SITE } from "@/config/site"
import { getHref, getPosts } from "@/features/blog/posts"
import { LOCALES, localizePath } from "@/libs/i18n"

/** Every page exists in both languages: only the English paths are listed. */
async function getPaths() {
  const posts = await getPosts("en")
  const docs = await getCollection("docs", ({ id }) => !id.startsWith("es/"))

  return [
    { path: "/", priority: "1.0" },
    { path: "/blog", priority: "0.7" },
    ...posts.map((post) => ({ path: getHref(post, "en"), priority: "0.5" })),
    ...docs.map(({ id }) => ({ path: `/${id}`, priority: "0.6" }))
  ]
}

export const GET: APIRoute = async () => {
  const lastModified = new Date().toISOString()
  const routes = (await getPaths()).flatMap((route) =>
    LOCALES.map((locale) => ({
      ...route,
      path: localizePath(route.path, locale)
    }))
  )

  const urls = routes
    .map(
      (route) => `  <url>
    <loc>${SITE.seo.url}${route.path}</loc>
    <lastmod>${lastModified}</lastmod>
    <changefreq>monthly</changefreq>
    <priority>${route.priority}</priority>
  </url>`
    )
    .join("\n")

  const body = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls}
</urlset>
`

  return new Response(body, {
    headers: { "Content-Type": "application/xml; charset=utf-8" }
  })
}
