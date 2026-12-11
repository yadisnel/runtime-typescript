# Contract: assets

Asset imports, components and served paths.

### `asset imports`

```ts
import logo from "../assets/logo.png"; // { url: string; width: i32; height: i32; blur: string | null; type: string }
```

Images give their URL, size and an optional blur placeholder (section 10.1); a missing file is `module::not-found` at compile time; unused assets are not included.

### `css modules`

```ts
import styles from "./perfil.module.css"; // { tarjeta: string; titulo: string }
```

Class names are typed and scoped by a hash of the file; a class used in TypeScript and absent from the CSS is `asset::css-class`.

### `global css`

```ts
import "../assets/global.css";
```

Added to every page that imports it, directly or through its layout.

### `font imports`

```ts
import inter from "../assets/Inter.woff2"; // { family: string; url: string }
```

Fonts are subset to the characters used by the project's literal text plus `[build.fonts] keep` ranges, and preloaded.

### `Image`

```ts
function Image(props: { src: ImageAsset; alt: string; sizes?: string; widths?: i32[]; loading?: "lazy" | "eager"; priority?: boolean; placeholder?: "blur" | "none" } & JSX.ImgHTMLAttributes): JSX.Element;
```

Emits `<img>` (or `<picture>` with AVIF and WebP sources) with `srcset`, `width`, `height`, `loading` and `decoding=async`; widths default to 1x and 2x of the rendered width from `sizes`.

### `Font`

```ts
function Font(props: { font: FontAsset; display?: "swap" | "optional" }): JSX.Element;
```

Emits the `@font-face`, the preload link and the subset.

### `asset`

```ts
function asset(path: string): AssetRef;
```

A literal path to any file under `assets/` resolved at build time, for files not imported by modules (for example `robots.txt`).

### `/_a/`

```ts
GET /_a/<name>.<hash>.<ext>
```

Served from memory (embedded) or with `sendfile` (files next to the executable) with `Cache-Control: public, max-age=31536000, immutable`, `ETag` equal to the hash, and the precompressed brotli or gzip variant chosen by `Accept-Encoding`.

The on-demand image endpoint `/_rt/img` belongs to 051 (`imageRoute`); build-time images of this contract never
go through it.
