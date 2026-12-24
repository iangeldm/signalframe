// Generates the PNG icons from public/icon.svg.
// Usage: pnpm icons
import { mkdir } from "node:fs/promises"
import path from "node:path"
import sharp from "sharp"

const SOURCE = "public/icon.svg"

const ICONS = [
  { file: "public/brand/logo.png", size: 512 },
  { file: "public/apple-touch-icon.png", size: 180 }
]

for (const { file, size } of ICONS) {
  await mkdir(path.dirname(file), { recursive: true })
  await sharp(SOURCE, { density: 300 }).resize(size, size).png().toFile(file)
}
