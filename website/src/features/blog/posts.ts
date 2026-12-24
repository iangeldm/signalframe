import { type CollectionEntry, getCollection } from "astro:content"
import { SITE } from "@/config/site"
import { type Locale, localizePath } from "@/libs/i18n"

export type Post = CollectionEntry<"blog">

/** Posts in one language, the newest version first. */
export async function getPosts(locale: Locale): Promise<Post[]> {
  const posts = await getCollection("blog", ({ id }) =>
    id.startsWith(`${locale}/`)
  )
  return posts.sort((a, b) =>
    b.data.version.localeCompare(a.data.version, "en", { numeric: true })
  )
}

export const getSlug = (post: Post) => post.id.replace(/^(en|es)\//, "")

export const getHref = (post: Post, locale: Locale) =>
  localizePath(`/blog/${getSlug(post)}`, locale)

export async function getPostPaths(locale: Locale) {
  const posts = await getPosts(locale)
  return posts.map((post, i) => ({
    params: { slug: getSlug(post) },
    props: { post, newer: posts[i - 1], older: posts[i + 1] }
  }))
}

export const formatDate = (date: Date, locale: Locale) =>
  date.toLocaleDateString(locale, { dateStyle: "long", timeZone: "UTC" })

export const releaseUrl = (version: string) =>
  `${SITE.social.github}/releases/tag/v${version}`

export const compareUrl = (from: string, to: string) =>
  `${SITE.social.github}/compare/v${from}...v${to}`
