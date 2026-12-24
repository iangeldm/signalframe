import { SITE } from "@/config/site"

const API_URL = SITE.social.github.replace(
  "https://github.com/",
  "https://api.github.com/repos/"
)

/** Stars of the repository, or null when GitHub doesn't answer. */
export async function fetchStars(): Promise<number | null> {
  try {
    const response = await fetch(API_URL, {
      headers: { Accept: "application/vnd.github+json" },
      signal: AbortSignal.timeout(5000)
    })
    if (!response.ok) return null
    const { stargazers_count: stars } = (await response.json()) as {
      stargazers_count?: unknown
    }
    return typeof stars === "number" ? stars : null
  } catch {
    return null
  }
}

let atBuild: Promise<number | null> | undefined

/** One request per build: the number is in the page before any script runs. */
export const getBuildStars = () => (atBuild ??= fetchStars())

export const formatStars = (stars: number) =>
  new Intl.NumberFormat("en", {
    notation: "compact",
    maximumFractionDigits: 1
  })
    .format(stars)
    .toLowerCase()
