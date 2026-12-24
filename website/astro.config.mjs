import { defineConfig } from "astro/config"
import starlight from "@astrojs/starlight"
import tailwindcss from "@tailwindcss/vite"
import { starlightConfig } from "./src/config/starlight"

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
  integrations: [starlight(starlightConfig(site))],
  vite: {
    plugins: [tailwindcss()]
  }
})
