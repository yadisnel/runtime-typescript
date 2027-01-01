# Contract: assets

Asset imports, components and served paths.

### `asset imports`

```ts
import logo from "../assets/logo.png";
// { url: string; width: i32; height: i32; blur: string | null; type: string;
//   sources: { type: string; width: i32; url: string }[] }
```

Images give their URL, size and an optional blur placeholder; a missing file is `module::not-found` at compile time; unused assets are not included.

`sources` has the smaller files, in AVIF and then in WebP, for each width that the `Image` components of the project ask
for. An `Image` whose `src` comes from a value that a component receives asks for its widths of every image.
Those files have the colours of sRGB: rt changes the colours of an image whose ICC profile has a matrix, as the photographs
of telephones do, or is of greys. The same goes for an `Image` that a module exports again or gives another name: it asks for
the widths of any screen.

An SVG, an AVIF, and a GIF or a WebP with several frames are served as they are, with no `sources` and no `blur`. A file
that is not an image that rt reads is `asset::image`.

### `css modules`

```ts
import styles from "./perfil.module.css"; // { tarjeta: string; titulo: string }
```

Class names are typed and scoped by a hash of the file; a class used in TypeScript and absent from the CSS is `asset::css-class`. A sheet that is
not right is `asset::css`, at its place in the sheet, and then the classes that the program reads of it are no error.
`:global(.name)` leaves a name as it is. `composes`, `:local` and a `:global` without brackets, which other tools have, are
`asset::css`: an element with two classes has both names in its `class`.

### `global css`

```ts
import "../assets/global.css";
```

Added to every page that imports it, directly or through its layout. The sheets that it imports with `@import` take
the place of the import, inside the layer, the condition and the media query that it has. A `url()` is a path from the
folder of its sheet: the file is served whole, a font too, since the sheet may show any character with it.

The sheets of a page are those that its layouts, its error pages, its slots and the page itself import, in the order in
which their modules run. The head has the rules that the page can match, in one `<style>` for each sheet with the nonce of
the policy, and the link of each whole sheet is at the end of the body. A rule can match when the modules of the page write
all the elements and the classes that its selector names. A class of a CSS module counts when the code reads it. Any other
class counts when it is a word of a text of the code, or when it begins or ends as a text that the code joins to a value:
`btn-${size}` counts for every class that begins with `btn-`. The head lacks the rules of a class that the program gets in
another way, and they come with the whole sheet.

A page whose modules use `unsafeHTML` has the links in the head, without a `<style>`, since that HTML may have anything.
Under `rt dev` every page does the same.

With a CDN, the usual `Content-Security-Policy` lets scripts, styles, images, fonts and media come from its origin too.

### `font imports`

```ts
import inter from "../assets/Inter.woff2"; // { family: string; url: string; weight: string; style: string }
```

Fonts are cut to the characters of the literal text of the project and of its packages, in upper and lower case, those of the
texts of its style sheets, as in `content: "→"`, and those of `[build.fonts] keep`, and preloaded. TrueType, OpenType, WOFF and WOFF2 files are read, and a WOFF2 is served. A file that is
not one of them is `asset::font`.

`weight` and `style` are what the file says of itself, as `@font-face` takes them: `700` and `italic`, or `100 900` for a
variable font with those weights.

`keep` has ranges written as in `unicode-range`: `["U+0020-007E", "U+20AC"]`. Without it, the fonts keep the
printable ASCII characters, `U+0020-007E`. A project whose pages show other characters that are not in its code, such as
the names of its users, lists them there: a character that the font lacks is shown with the next font of the page.

### `file imports`

```ts
import robots from "../assets/robots.txt"; // { url: string; type: string }
```

Any other file is served as it is, with the type of its extension, as `text/vtt` for the subtitles of a video. One that rt does
not know is `application/octet-stream`.

### `Image`

```ts
function Image(props: { src: ImageAsset; alt: string; sizes?: string; widths?: i32[]; loading?: "lazy" | "eager"; priority?: boolean; placeholder?: "blur" | "none" } & Omit<JSX.ImgHTMLAttributes, "alt" | "src" | "srcSet">): JSX.Element;
```

Emits `<img>` (or `<picture>` with AVIF and WebP sources) with `srcset`, `width`, `height`, `loading` and `decoding=async`; widths default to 1x and 2x of the rendered width from `sizes`,
or from `width` or `height` when there is no `sizes`. An image that says none of them has its own width and half of it, and one
with a width that only the program knows has those of the usual screens.

`width` and `height` are those of the image. With only one of them, the other follows the shape of the image, so
the page has the room before the image comes. When the one there is depends on the page, as `50%`, only the browser knows
the other, which has no attribute. `loading` is `lazy`, and then `sizes` begins with `auto`, with which the
browser takes the width that the image has in the page. Without `sizes`, an image is as wide as its `width`, or as the
screen when that is narrower or the `width` is no number of pixels.

`priority` is for the image that a page shows first: it is `eager`, with `fetchpriority="high"`, and the head of the page
tells the browser to ask for it. `placeholder="blur"` puts the blurred copy behind the image. The copy stays there, so it
shows through an image that is transparent; by default there is none.

### `Font`

```ts
function Font(props: { font: FontAsset; display?: "swap" | "optional" }): JSX.Element;
```

Emits the `@font-face`, the preload link and the subset. Both go in the head, once for each file. `display` is `swap` by
default. A CDN has to answer with `Access-Control-Allow-Origin`, without which no browser uses a font of another site.

### `asset`

```ts
function asset(path: string): AssetRef;
```

An `AssetRef` is `{ url: string; type: string }`. A literal path to any file under `assets/` resolved at build time, for files not imported by modules (for example `robots.txt`).
The file is served as it is, also an image or a style sheet. A path that is not a text in the call, or that has `.` or
`..`, is `asset::path`, and a file that is not there is `module::not-found`. A link that leads out of
the project is `module::outside-project`, as in an `import`. A program that calls `asset` through another name that it gave
the function gets a `TypeError`.

### `/_a/`

```ts
GET /_a/<name>.<hash>.<ext>
```

Served from memory (embedded) or with `sendfile` (files next to the executable) with `Cache-Control: public, max-age=31536000, immutable`, an `ETag`, and the precompressed brotli or gzip variant chosen by `Accept-Encoding`.
The `ETag` is the hash, with `-br` or `-gz` after it for a variant, since two forms of a file do not share a tag
(RFC 9110, section 8.8.3). A client that has it, by `If-None-Match`, gets `304`. A client may ask for a part with `Range`,
as a player of video does, and gets `206`. Only `GET` and `HEAD` are answered; a
name that the build does not have is `404`. These requests do not reach the `fetch` of the program, and no rule of
`[[redirects]]` or `[[rewrites]]` applies to them. With `routing.base_path`, the folder is under it.

HTTP/2 has no `sendfile`: the file goes in pieces of 64 KiB, each one read when the client has taken the one before. A
file with fewer bytes than when the program was built ends the answer: HTTP/2 resets the stream, and HTTP/1.1 closes the
connection.

The hash of a file is that of its bytes. That of a smaller image is of the image it comes from and of how it is made, so
its name is known before its pixels are, and the images are made while the code is compiled.

With `--cdn <url>`, or `build.assets.cdn`, each address begins with that of the CDN, which is written whole, as in
`https://cdn.example.com`. Every file is then in `dist/<app>.assets/`, with `manifest.json`: `{ "files": [{ "file",
"url", "type", "size" }] }`.

The on-demand image endpoint `/_rt/img` is that of `imageRoute`; build-time images of this contract never
go through it.
