// The images, the fonts and the files of a page.
import { attribute, declarations, url, urls } from "./elements.ts";
import { type Element, Html } from "./html.ts";
import type { JSX } from "./jsx-runtime.ts";
import type { StyleProperties } from "./style.ts";

/** A smaller file of an image. */
export interface ImageSource {
  readonly type: string;
  readonly width: i32;
  readonly url: string;
}

/** What the import of an image gives. */
export interface ImageAsset {
  readonly url: string;
  readonly width: i32;
  readonly height: i32;
  /** A small blurred copy, as a `data:` address. */
  readonly blur: string | null;
  readonly type: string;
  readonly sources: readonly ImageSource[];
}

/** What the import of a font gives. */
export interface FontAsset {
  readonly family: string;
  readonly url: string;
  /** Its weight, or the lightest and the boldest of a variable font. */
  readonly weight: string;
  readonly style: string;
}

/** What `asset` gives. */
export interface AssetRef {
  readonly url: string;
  readonly type: string;
}

/** The attributes of an `Image`. */
export interface ImageProps extends Omit<JSX.ImgHTMLAttributes, "alt" | "src" | "srcSet"> {
  readonly src: ImageAsset;
  /** What the image shows, for who does not see it; empty when it only decorates. */
  readonly alt: string;
  /** The widths of the smaller files, in pixels. */
  readonly widths?: readonly i32[];
  /** Whether it is what the page shows first: the browser asks for it before the others. */
  readonly priority?: boolean;
  /** What is in its place until it comes. By default, `none`. */
  readonly placeholder?: "blur" | "none";
}

/** The smaller files of one type. */
interface Sources {
  readonly type: string;
  readonly srcSet: string;
}

function sourcesOf(image: ImageAsset, widths: readonly i32[] | undefined): readonly Sources[] {
  const isAsked = (width: i32): boolean =>
    widths === undefined ||
    widths.includes(width) ||
    // The widest file is in the place of those that would be wider than the image.
    (width === image.width && widths.some((asked) => asked > width));
  const asked = image.sources.filter((source) => isAsked(source.width));
  return [...new Set(asked.map((source) => source.type))].map((type) => ({
    type,
    srcSet: asked
      .filter((source) => source.type === type)
      .map((source) => `${source.url} ${source.width}w`)
      .join(", "),
  }));
}

/** The `width` and the `height` of the element: what the program does not say comes from the shape of the image. */
function sizeOf(
  image: ImageAsset,
  width: string | number | undefined,
  height: string | number | undefined,
): readonly [width: string | number | undefined, height: string | number | undefined] {
  const ratio = image.width / image.height;
  if (width === undefined && height === undefined) {
    return [image.width, image.height];
  }
  // The browser knows the other side of one that is a part of the page, as `50%`.
  if (height === undefined) {
    return [width, sideFor(width, image.height / image.width)];
  }
  return [width ?? sideFor(height, ratio), height];
}

/** The side of an image that goes with `other`, which is `ratio` times it; none for one that is no number of pixels. */
function sideFor(other: string | number | undefined, ratio: number): number | undefined {
  const pixels = Number(other);
  return Number.isNaN(pixels) ? undefined : Math.round(pixels * ratio);
}

/** How wide an image is in the page. Only the page knows it for a width that is no number of pixels, as `50%`. */
function widthIn(width: string | number | undefined): string {
  const pixels = Number(width ?? "");
  return width === undefined || Number.isNaN(pixels)
    ? "100vw"
    : `(min-width: ${pixels}px) ${pixels}px, 100vw`;
}

function styleOf(blur: string | null, style: string | StyleProperties | undefined):
  | string
  | StyleProperties
  | undefined {
  if (blur === null) {
    return style;
  }
  // An object of styles has no `url`, which the build can write and a value of the program cannot.
  const own = typeof style === "object" ? declarations(style) : style ?? "";
  return `background-size:cover;background-image:url("${blur}");${own}`;
}

/** Tells the browser in the head of the page to ask for the image. */
function preload(image: ImageAsset, sources: Sources | undefined, sizes: string): Element {
  return new Html((to) => {
    const content = to.inner(to.scope);
    content.raw('<link rel="preload" as="image" fetchpriority="high"');
    if (sources === undefined) {
      url(content, "href", image.url);
    } else {
      attribute(content, "type", sources.type);
      urls(content, "imagesrcset", sources.srcSet);
      attribute(content, "imagesizes", sizes);
    }
    content.raw(">");
    to.page.keep(`image=${image.url}`, content);
  });
}

/**
 * An image of the project, in the format and the size that suit each screen.
 * @example
 * ```ts
 * function Cover({ photo }: { photo: ImageAsset }) {
 *   return <Image src={photo} alt="The harbour at dawn" sizes="100vw" priority />;
 * }
 * function smallest(photo: ImageAsset): ImageSource | undefined {
 *   return photo.sources.at(0);
 * }
 * const props = (photo: ImageAsset): ImageProps => ({ src: photo, alt: "" });
 * ```
 */
export function Image({
  src,
  alt,
  sizes,
  widths,
  priority = false,
  placeholder = "none",
  loading = priority ? "eager" : "lazy",
  decoding = "async",
  fetchPriority = priority ? "high" : undefined,
  width,
  height,
  style,
  ...rest
}: ImageProps): JSX.Element {
  const sources = sourcesOf(src, widths);
  const [shownWidth, shownHeight] = sizeOf(src, width, height);
  // The browser knows how wide a lazy image is when it asks for it.
  const known = loading === "lazy" ? "auto, " : "";
  const shown = sizes ?? known + widthIn(shownWidth);
  const image = (
    <img
      {...rest}
      src={src.url}
      alt={alt}
      width={shownWidth}
      height={shownHeight}
      loading={loading}
      decoding={decoding}
      fetchPriority={fetchPriority}
      sizes={sources.length === 0 ? undefined : shown}
      style={styleOf(placeholder === "blur" ? src.blur : null, style)}
    />
  );
  return (
    <>
      {priority ? preload(src, sources.at(0), shown) : null}
      {
        sources.length === 0
          ? image
          : (
              <picture>
                {sources.map((one) => <source type={one.type} srcSet={one.srcSet} sizes={shown} />)}
                {image}
              </picture>
            )
      }
    </>
  );
}

/** What ends a string of CSS or the `style` that has it, by its code. */
function quoted(text: string): string {
  return `"${text.replace(/["\\<\n\r\f]/g, (one) => `\\${one.charCodeAt(0).toString(16)} `)}"`;
}

/** The font that a `Font` brings, and what the page shows until it comes. */
export interface FontProps {
  readonly font: FontAsset;
  /** What the page shows while the font comes. By default, `swap`: another font. */
  readonly display?: "swap" | "optional";
}

/**
 * Makes the family of a font known to the page, and tells the browser to ask for it before it reads the text.
 * @example
 * ```ts
 * function Titles({ font }: { font: FontAsset }) {
 *   return <Font font={font} display="optional" />;
 * }
 * const props = (font: FontAsset): FontProps => ({ font });
 * ```
 */
export function Font({ font, display = "swap" }: FontProps): JSX.Element {
  return new Html((to) => {
    const content = to.inner(to.scope);
    const { nonce } = to.page;
    content.raw('<link rel="preload" as="font"');
    attribute(content, "type", `font/${font.url.slice(font.url.lastIndexOf(".") + 1)}`);
    url(content, "href", font.url);
    // A browser asks for a font without the cookies, also from the same site.
    content.raw(" crossorigin><style");
    attribute(content, "nonce", nonce === "" ? null : nonce);
    content.raw(
      `>@font-face{font-family:${quoted(font.family)};src:url(${quoted(font.url)});` +
        `font-weight:${font.weight};font-style:${font.style};font-display:${display}}</style>`,
    );
    to.page.keep(`font=${font.url}`, content);
  });
}

/**
 * The file `path` of the folder `assets/` of the project. The build reads the path, which is a text in the call, and puts
 * the file in its place.
 * @example
 * ```ts
 * function link(file: AssetRef) {
 *   return <a href={file.url} type={file.type}>Prices</a>;
 * }
 * const prices = () => link(asset("prices.txt"));
 * ```
 */
export function asset(path: string): AssetRef;
/** The call as the build leaves it. */
export function asset(file: AssetRef): AssetRef;
export function asset(given: string | AssetRef): AssetRef {
  if (typeof given !== "string") {
    return given;
  }
  throw new TypeError(
    `\`asset\` takes a text in the call, and was called in another way for \`${given}\``,
  );
}
