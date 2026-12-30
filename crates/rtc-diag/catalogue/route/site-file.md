+++
severity = "error"
summary = "A `sitemap.ts`, `robots.ts` or `manifest.ts` does not give its file."
help = "Export by default a function without parameters that gives `SitemapEntry[]`, `RobotsRules` or `WebAppManifest`, or move the file to a folder of `src/routes/` if it is a route."
+++

In `src/routes/`, `sitemap.ts` is for `/sitemap.xml`, `robots.ts` for `/robots.txt` and `manifest.ts` for
`/manifest.webmanifest`. The server writes each file with what the default export gives. The types come from `rt:http`.

```ts wrong
// src/routes/robots.ts
export function GET(): Response {
  return new Response("User-agent: *");
}
```

```ts right
// src/routes/robots.ts
import type { RobotsRules } from "rt:http";

export default function robots(): RobotsRules {
  return { rules: { userAgent: "*", disallow: "/admin" }, sitemap: "/sitemap.xml" };
}
```
