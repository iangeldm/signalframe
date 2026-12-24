import { glob } from "astro/loaders"
import { z } from "astro/zod"
import { docsLoader } from "@astrojs/starlight/loaders"
import { docsSchema } from "@astrojs/starlight/schema"
import { defineCollection } from "astro:content"

const docs = defineCollection({ loader: docsLoader(), schema: docsSchema() })

/** One post per version of the app, in blog/en and blog/es. */
const blog = defineCollection({
  loader: glob({ pattern: "{en,es}/*.md", base: "./src/content/blog" }),
  schema: z.object({
    version: z.string().regex(/^\d+\.\d+\.\d+$/),
    title: z.string(),
    summary: z.string(),
    date: z.coerce.date(),
    /** False for versions without a GitHub release. */
    published: z.boolean().default(true),
    /** Previous version with a tag, to link the comparison on GitHub. */
    previous: z.string().optional()
  })
})

export const collections = { docs, blog }
