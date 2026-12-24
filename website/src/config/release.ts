import type { Locale } from "@/libs/i18n"

/**
 * Latest published release. Update the version, size, date and checksum after
 * each GitHub Release: every download link of the site is built from here.
 */
const REPO_URL = "https://github.com/iangeldm/signalframe"
const VERSION = "0.8.1"
const FILE = `SignalFrame-${VERSION}-windows-x64.zip`
const DOWNLOAD_URL = `${REPO_URL}/releases/download/v${VERSION}`

export const RELEASE = {
  version: VERSION,
  date: "2026-12-23",
  zip: { file: FILE, url: `${DOWNLOAD_URL}/${FILE}`, bytes: 45_882_678 },
  sha256: "a7603468fe574023bcd90bc4b1dcc8c06f8ce244e3a688624709e78fadb2bf8b",
  sha256Url: `${DOWNLOAD_URL}/${FILE}.sha256`,
  notesUrl: `${REPO_URL}/releases/tag/v${VERSION}`,
  latestUrl: `${REPO_URL}/releases/latest`,
  allUrl: `${REPO_URL}/releases`
} as const

/** Decimal megabytes, the unit GitHub's file sizes are compared in. */
export const toMegabytes = (bytes: number, locale: Locale) =>
  new Intl.NumberFormat(locale, {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1
  }).format(bytes / 1_000_000)
