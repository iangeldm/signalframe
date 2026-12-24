import { defineConfig } from "astro/config"
import tailwindcss from "@tailwindcss/vite"

// SITE_URL wins; on Vercel the production domain is used. Without either the
// site falls back to localhost and is marked as noindex.
const vercelDomain = process.env.VERCEL_PROJECT_PRODUCTION_URL
const site =
  process.env.SITE_URL ||
  (vercelDomain ? `https://${vercelDomain}` : "http://localhost:4321")

export default defineConfig({
  site,
  output: "static",
  trailingSlash: "never",
  compressHTML: true,
  vite: {
    plugins: [tailwindcss()]
  }
})
