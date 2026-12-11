# Contract: metadata, SEO and page resources

Route exports, components and commands.

### `metadata`

```ts
export const metadata: Metadata;
```

Static metadata of a page or layout: `title` (string or `{ default, template: "%s | Shop" }`), `description`, `keywords`, `authors`, `robots`, `alternates` (`canonical`, `languages` for hreflang), `openGraph`, `twitter`, `icons`, `manifest`, `themeColor`, `viewport`, `verification`, `other`; merged from layouts to pages.

### `generateMetadata`

```ts
export async function generateMetadata(ctx: Ctx<P>, parent: Promise<ResolvedMetadata>): Promise<Metadata>;
```

Dynamic metadata from the loader's data; streamed into the head without delaying the shell.

### `jsonLd`

```ts
function jsonLd<T extends SchemaOrgThing>(data: T): JSX.Element;
```

A `<script type="application/ld+json">` with the data serialized and escaped for HTML; Schema.org types generated for the common vocabularies (Article, Product, Organization, BreadcrumbList, FAQPage, Event).

### `sitemap.ts`

```ts
export default async function sitemap(): Promise<SitemapEntry[]>;
```

Served at `/sitemap.xml` (and split into sitemap indexes over 50,000 URLs); entries with `url`, `lastModified`, `changeFrequency`, `priority`, `alternates.languages`, `images`.

### `robots.ts`

```ts
export default function robots(): RobotsRules;
```

Served at `/robots.txt`.

### `manifest.ts`

```ts
export default function manifest(): WebAppManifest;
```

Served at `/manifest.webmanifest`.

### `icon files`

```ts
src/routes/icon.png | icon.svg | apple-icon.png | favicon.ico
```

Hashed, linked from the head with sizes and types.

### `opengraph-image.tsx`

```ts
export default function Image(props: { params: P }): JSX.Element; export const size = { width: 1200, height: 630 };
```

Rendered to PNG with the renderer of D-043 at build time, or per request and cached when it reads params; linked as `og:image` and `twitter:image`.

### `ImageResponse`

```ts
function ImageResponse(element: JSX.Element, options: { width: i32; height: i32; fonts?: FontAsset[] }): Promise<Response>;
```

The same renderer from a route handler.

### `Script`

```ts
function Script(props: { src?: string; strategy?: "beforeInteractive" | "afterInteractive" | "lazyOnload" | "idle"; integrity?: string; children?: string }): JSX.Element;
```

Third-party scripts with a loading strategy, the CSP nonce of 056 and Subresource Integrity.

### `Early Hints`

```ts
103 Early Hints with Link: rel=preload / preconnect
```

The server sends `103 Early Hints` with the critical CSS, fonts and island modules of the route before rendering starts, over HTTP/1.1 and HTTP/2.

### `rt font add`

```ts
rt font add <family> [--weights 400,700] [--subsets latin]
```

Downloads an open-licensed font (OFL or Apache-2.0) from Google Fonts into `assets/fonts/` once, with its license file, so builds stay offline (principle IX).

### `service worker`

```ts
export const serviceWorker = { precache: "assets" | "pages" | "none", offline?: TypedHref };
```

Optional generated service worker: precaches hashed assets and chosen static pages, serves an offline page, never caches HTML from the server unless listed.
