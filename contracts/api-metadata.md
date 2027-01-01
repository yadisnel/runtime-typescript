# Contract: metadata, SEO and page resources

Route exports, components and commands.

### `metadata`

```ts
export const metadata: Metadata;
```

Static metadata of a page or layout: `title` (string or `{ default, template: "%s | Shop" }`), `description`, `keywords`, `authors`, `robots`, `alternates` (`canonical`, `languages` for hreflang), `openGraph`, `twitter`, `icons`, `manifest`, `themeColor`, `viewport`, `verification`, `other`; merged from layouts to pages.

- A page or a layout replaces the fields that it gives. `openGraph`, `twitter` and `alternates` are merged field by field.
- `title.template` is for the titles of the layouts and pages below. The title of its own layout is
  `title.default`. A template below replaces it. A `%s` is the place of the title.
- A path in `canonical`, `languages`, `images` or `url` becomes a whole URL with the address of the site. It is a path of
  the program, so it gets `routing.base_path`; a whole URL stays as it is.
- `alternates.languages` and `other` are of type `HashMap<string, string>`, since their keys are data.
  Their elements go in the order of the names, and so do the languages of a sitemap: a page gives the same text each
  time.
- `openGraph.title` and `openGraph.description` are those of the page when nobody gives them, and only if there is an
  `openGraph`.
- Every value is escaped, and a URL that is neither of HTTP nor of HTTPS throws a `TypeError`.

### `generateMetadata`

```ts
export async function generateMetadata(ctx: Ctx<P>, parent: Promise<ResolvedMetadata>): Promise<Metadata>;
```

Metadata that depend on the request, for a page or for a layout. It runs at the same time as the `loader`, and `parent`
has the metadata of the layouts around it. When it has ended by the time the page begins to go, its elements are in the head
of the document. Otherwise a script adds them later. A page may export `metadata` too, and `generateMetadata` replaces the
fields that it gives. When it throws, the page has no metadata, and an error with a status from 500 on goes to the log.

The address of the site is that of the request. A `<Title>` that a component gives comes before the title of the metadata.

### `jsonLd`

```ts
function jsonLd<T extends SchemaOrgThing>(data: T): JSX.Element;
```

A `<script type="application/ld+json">` with the data serialized and escaped for HTML. `SchemaOrgThing` has the types of
Schema.org for articles, products, organizations, people, breadcrumbs, frequent questions and events, told apart by `@type`, and `@context` is always `https://schema.org`. Several things go in
`@graph`, where one names another by its `@id`.

`<`, `>`, `&`, U+2028 and U+2029 are written as `\u003c` and the like, so no text of the data ends the script.

### `sitemap.ts`

```ts
export default async function sitemap(): Promise<SitemapEntry[]>;
```

Served at `/sitemap.xml` (and split into sitemap indexes over 50,000 URLs); entries with `url`, `lastModified`, `changeFrequency`, `priority`, `alternates.languages`, `images`.

A `url` may be a path of the program, which gets `routing.base_path`. `lastModified` is a `Date` or a `Timestamp`. With more than 50,000 entries or 50 MB,
`/sitemap.xml` is an index and its parts are `/sitemap-1.xml`, `/sitemap-2.xml` and so on. A `priority` out of 0 to 1
throws a `RangeError`, and a URL of another site or with more than 2,047 characters a `TypeError`.

### `robots.ts`

```ts
export default function robots(): RobotsRules;
```

Served at `/robots.txt`. `RobotsRules` has `rules`, each one with `userAgent` (`*` when it has none), `allow`,
`disallow` and `crawlDelay`, and `sitemap`, with one URL or several, where a path gets `routing.base_path`. The paths of
the rules go as they are written. A path starts with `/`, and a rule without paths
allows everything. A name or a path that would start another line throws a `TypeError`.

### `manifest.ts`

```ts
export default function manifest(): WebAppManifest;
```

Served at `/manifest.webmanifest` as `application/manifest+json`. `WebAppManifest` has the members of the W3C manifest with
their names (`short_name`, `start_url`).

The three functions have no parameters, so what they give is the same for every request. The server keeps it with the
default life of `cached`: it is made again in the background after 15 minutes, or when a tag of `cacheTag` changes. The answer has
`Cache-Control: public, max-age=300`. A function of another type does not compile (`route::site-file`).

### `icon files`

```ts
src/routes/icon.png | icon.svg | apple-icon.png | favicon.ico
```

Hashed, linked from the head with sizes and types.

They go directly in `src/routes/`, in a group or in the folder of a host. `apple-icon.png` has the `rel`
`apple-touch-icon`. The sizes of `favicon.ico` are those of its images, and that of an SVG is `any`. The icons of the
files take the place of the `icons` of a layout of the same folder.

### `opengraph-image.tsx`

```ts
export default function Image(props: { params: P }): JSX.Element; export const size = { width: 1200, height: 630 };
```

Rendered to PNG with the renderer at build time, or per request and cached when it reads params; linked as `og:image` and `twitter:image`.

- The image of a folder is for its pages and those of the folders inside it, until one has its own. It is at
  `opengraph-image.png` of the address of the folder. The file may be `async`.
- It takes the place of the images that a layout of its folder says. A page or a layout further in that says its own in
  `openGraph.images` or `twitter.images` has those.
- Without `size`, the image has 1200 by 630 pixels. `export const fonts = [inter]` gives the fonts of its text.
- The server makes an image the first time that somebody asks for it, one for each value of `params`, and keeps it with
  the default life of `cached`. The answer has `Cache-Control: public, max-age=300`.
- `twitter.card` is `summary_large_image` when a page has images for it and says no card.

### `ImageResponse`

```ts
function ImageResponse(element: JSX.Element, options: { width: i32; height: i32; fonts?: FontAsset[] }): Promise<Response>;
```

The same renderer from a route handler. A failure is a `TypeError`.

- `FontAsset` is what the import of a font gives. A font that a program imports only has the characters of the texts of the
  project, so `[build.fonts] keep` has to name those of the texts that come from elsewhere.
- The pictures are files that the program imports, or `data:` addresses. The server asks no address for a picture.
- `style`, `width` and `height` of `img` are the only attributes that count.

#### Styles of a social image

An element is a box, a `span` with text inside a line, or an `img`. The root is as large as the image. The properties of
the list work as in CSS; any other one, and any other value, is an error with the name of the property and its value.

- Boxes: `display` (`block`, `flex`, `none`), `position` (`relative`, `absolute`), `top`, `right`, `bottom`, `left`,
  `inset`, `width`, `height`, `min-width`, `min-height`, `max-width`, `max-height`, `margin` and `padding` with their
  sides, `overflow` (`visible`, `hidden`) and `opacity`.
- Flexible boxes: `flex-direction`, `flex-wrap`, `flex-flow`, `flex-grow`, `flex-shrink`, `flex-basis`, `flex`,
  `justify-content`, `align-items`, `align-self`, `align-content`, `gap`, `row-gap` and `column-gap`. There is no
  alignment by the baseline.
- Borders and backgrounds: `border` and its sides with `solid` or `none`, `border-width`, `border-style`,
  `border-color`, `border-radius` and its corners, `background`, `background-color` and `background-image` with
  `linear-gradient` and `radial-gradient`.
- Images: `object-fit` (`fill`, `contain`, `cover`). The files are PNG, JPEG, WebP, GIF or SVG.
- An SVG may come from anybody, so what it asks for has an end, and one that goes over it is a `TypeError`. To read it, it
  has the work of 1,000,000 elements: an element counts each time that it is used, 16 bytes of text count as another, and
  a letter with a position of its own, as some thirty. There are at most 128 elements one inside another, with the masks
  and patterns that each one uses. To paint it, it may go over each pixel of the picture 256 times and over 67,108,864
  pixels more, and 1,140,850,688 at most. The SVG files inside another are drawn up to four levels.
- Text: `color`, `font-family`, `font-size`, `font-weight`, `font-style`, `line-height`, `letter-spacing`, `text-align` (`start`,
  `end`, `left`, `center`, `right`), `text-transform`, `text-decoration` (`none`, `underline`, `line-through`),
  `white-space` (`normal`, `nowrap`, `pre`, `pre-wrap`), `text-overflow` (`clip`, `ellipsis`), `line-clamp` and
  `direction`. The lines of `text-decoration` are as thick as a tenth of `font-size`, in whole pixels and one at least,
  and go by the first font of the text, as in Chrome.

Lengths are in `px`, `em`, `rem` (16 px) or `%`, and a number without a unit is in `px`. These differ from a page:

- `box-sizing` is `border-box`, and margins do not collapse.
- A box with `position: absolute` goes by its parent.
- A word longer than its line breaks between two graphemes.
- Each character takes the first font of `font-family` that has it, and then the first one of the image that does. Text
  without any font is an error. A glyph is drawn by its outline, in the colour of its text.

### `Script`

```ts
function Script(props: { src?: string; strategy?: "beforeInteractive" | "afterInteractive" | "lazyOnload" | "idle"; integrity?: string; children?: string }): JSX.Element;
```

Third-party scripts with a loading strategy, the CSP nonce and Subresource Integrity.

A `Script` has either `src` or its code inside. The strategy says when it runs:

- `beforeInteractive`: before any other script, from the head. Only the first layout can have one, the `_layout.tsx` of
  `src/routes/`, of a group or of the folder of a host (`ui::script-place`).
- `afterInteractive`, the default: when the document has been read. A script with `src` has `defer`.
- `lazyOnload`: after the `load` event, when the browser has nothing to do.
- `idle`: when the browser has nothing to do, without waiting for `load`.

A browser runs a script whose `integrity` it does not understand, so one without a hash of `sha256`, `sha384` or `sha512`
throws a `TypeError`, and so does an `integrity` without `src`. The element has `crossorigin="anonymous"`, without which the
hash of a file of another site is not checked. The nonce is that of the request of the page, also inside a `cachedComponent`,
whose HTML gets the one of each page. `render` needs the `ctx` of the request for it. What `renderToString` gives has none.

### `Early Hints`

```ts
103 Early Hints with Link: rel=preload / preconnect
```

The server sends `103 Early Hints` with the critical CSS, fonts and island modules of the route before rendering starts, over HTTP/1.1 and HTTP/2.

They go when the program has to wait for something, as the `loader`, before it answers. A page that is ready at once has its
links in its own head. A client of HTTP/1.0 gets none (RFC 8297, section 2).

The modules are the one of the runtime and those of the islands with the strategy `load` that the page and its layouts
import, each with `rel=modulepreload`. An island that is a part of another has no module of its own there. An island whose
options are not written in its call is not named, nor are the files with the texts of a language, which the server knows
when it draws the page.

### `rt font add`

```ts
rt font add <family> [--weights 400,700] [--subsets latin]
```

Downloads an open-licensed font (OFL or Apache-2.0) from Google Fonts into `assets/fonts/` once, with its license file, so builds stay offline (principle IX).

The files go to a folder with the name of the family in small letters: `assets/fonts/open-sans/` has
`open-sans-400-latin.woff2`, one file for each weight and subset, and `LICENSE.txt`. A variable font has one file for all
its weights, `inter-400-700-latin.woff2`. Without options, the weight is 400 and the subset `latin`. The license is the one
of the repository of Google Fonts, and a family with another license is refused before any font is downloaded. A folder
that is there already is left as it is, and the command says so.

### `rt check --seo`

```ts
rt check --seo [--format text|json|sarif] [--deny-warnings]
```

Does what `rt check` does, and also looks for pages with the same canonical URL. A search engine keeps one page for each
canonical URL and leaves the others out of its results.

- Each group of pages with the same URL is a warning, `route::same-canonical`, with the route of each page and the places
  that give the URL. The exit code is 0 with warnings, and 1 with `--deny-warnings` or `build.deny_warnings`.
- The URL of a page is the one it has once its metadata are merged with those of its layouts. The pages that take the
  `canonical` of a layout have the same one.
- A path, under `routing.base_path`, and a whole URL are compared with the address of `build.site`. A page in the folder of a host has the address of that
  host.
- A URL that is known only while the program runs is not compared: one made with `ctx`, or metadata that come from another
  module.
- It looks at all the pages of the project, so it takes no paths, and it does not go with `--boundaries` or `--security`.

### `service worker`

```ts
export const serviceWorker = { precache: "assets" | "pages" | "none", offline?: TypedHref };
```

`src/routes/_layout.tsx` exports it, and the site has a service worker at `/sw.js`, below `routing.base_path`. The build reads
the rules from the text of the file, so they are written with literals. Every page starts the worker when it has loaded.

- `"assets"`: the browser keeps the scripts, the style sheets and the fonts of the build, whose names have the hash of their
  bytes. The images come from the network.
- `"pages"`: it keeps those and each page that the build makes whole.
- `"none"`: it keeps neither. Without `offline` the worker removes itself and all that the ones before it kept, which is how a
  site stops having one.

`offline` is a page with `prerender = true`. The browser keeps it with the files that it names, and shows it without a
network in the place of a page that it does not have. The pages that it has come from the network when there is one.

The worker asks for the pages without cookies. It never keeps an answer with `Set-Cookie`, with `Cache-Control: private` or
with `no-store`, nor a redirection or an error, nor a page that the build does not list. It takes the place of the one before
when no page of the site is open, and then removes what that one kept. In `rt dev` the worker removes itself.
