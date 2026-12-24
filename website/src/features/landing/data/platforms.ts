import facebook from "@/assets/platforms/facebook.svg"
import instagram from "@/assets/platforms/instagram.svg"
import kick from "@/assets/platforms/kick.svg"
import linkedin from "@/assets/platforms/linkedin.svg"
import tiktok from "@/assets/platforms/tiktok.svg"
import twitch from "@/assets/platforms/twitch.svg"
import x from "@/assets/platforms/x.svg"
import youtube from "@/assets/platforms/youtube.svg"

export type Canvas = "horizontal" | "vertical"

/** Limits from `Platform::max_bitrate_kbps` in the app (src/config.rs). */
export const PLATFORMS = [
  {
    name: "YouTube",
    icon: youtube.src,
    canvas: "horizontal",
    max: 51_000,
    on: true
  },
  {
    name: "Twitch",
    icon: twitch.src,
    canvas: "horizontal",
    max: 8_500,
    on: true
  },
  { name: "Kick", icon: kick.src, canvas: "horizontal", max: 8_000, on: true },
  {
    name: "Instagram",
    icon: instagram.src,
    canvas: "vertical",
    max: 6_000,
    on: false
  },
  {
    name: "TikTok",
    icon: tiktok.src,
    canvas: "vertical",
    max: 6_000,
    on: true
  },
  { name: "X", icon: x.src, canvas: "horizontal", max: 12_000, on: false },
  {
    name: "Facebook",
    icon: facebook.src,
    canvas: "horizontal",
    max: 9_000,
    on: false
  },
  {
    name: "LinkedIn",
    icon: linkedin.src,
    canvas: "horizontal",
    max: 6_000,
    on: false
  }
] as const satisfies ReadonlyArray<{
  name: string
  icon: string
  canvas: Canvas
  max: number
  on: boolean
}>

/** Example settings of the demo; 6000 is the app's vertical default. */
export const CANVAS_BITRATE = { horizontal: 9_000, vertical: 6_000 } as const
