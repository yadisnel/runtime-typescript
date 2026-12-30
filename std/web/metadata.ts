// The metadata of a page (068 FR-002): what a layout or a page exports, and how those of a route become one.

import type { HashMap } from "../collections/structures/hashmap.ts";

/** The title of a layout: its own, and the form of those below, whose `%s` is the title. */
export interface TitleTemplate {
  default: string;
  template: string;
}

/** Who wrote a page. */
export interface Author {
  name: string;
  url?: string;
}

/** What a search engine may do with the page. */
export interface RobotsMetadata {
  index?: boolean;
  follow?: boolean;
  noarchive?: boolean;
  nosnippet?: boolean;
  noimageindex?: boolean;
  /** The most characters of a summary; -1 for no limit. */
  maxSnippet?: i32;
  maxImagePreview?: "none" | "standard" | "large";
  /** The most seconds of a video; -1 for no limit. */
  maxVideoPreview?: i32;
}

/** The other addresses of a page. */
export interface Alternates {
  /** The address of the page among those that show the same. */
  canonical?: string;
  /** The page in other languages, by the code of each one, or `x-default`. */
  languages?: HashMap<string, string>;
}

/** An image that a page has when it is shared. */
export interface MetadataImage {
  url: string;
  width?: i32;
  height?: i32;
  alt?: string;
  type?: string;
}

/** What the applications that read Open Graph show of a page. */
export interface OpenGraph {
  type?: "website" | "article" | "book" | "profile";
  title?: string;
  description?: string;
  url?: string;
  siteName?: string;
  locale?: string;
  images?: MetadataImage[];
}

/** What X shows of a page. */
export interface Twitter {
  card?: "summary" | "summary_large_image" | "app" | "player";
  site?: string;
  creator?: string;
  title?: string;
  description?: string;
  images?: MetadataImage[];
}

/** An icon of the page. */
export interface Icon {
  url: string;
  rel?: "icon" | "apple-touch-icon" | "mask-icon";
  type?: string;
  sizes?: string;
}

/** The codes that show a search engine who the site is of. */
export interface Verification {
  google?: string;
  bing?: string;
  yandex?: string;
}

/** The fields that a title does not change. */
interface Fields {
  description?: string;
  keywords?: string[];
  authors?: Author[];
  robots?: RobotsMetadata;
  alternates?: Alternates;
  openGraph?: OpenGraph;
  twitter?: Twitter;
  icons?: Icon[];
  /** The address of the manifest. */
  manifest?: string;
  themeColor?: string;
  viewport?: string;
  verification?: Verification;
  /** Other `<meta name>`, by their names. */
  other?: HashMap<string, string>;
}

/**
 * What the head of a page says of it, which a route exports as `metadata` or gives with `generateMetadata`.
 * @example
 * ```ts
 * export const metadata: Metadata = {
 *   title: { default: "Shop", template: "%s · Shop" },
 *   description: "Shoes and bags",
 *   openGraph: { images: [{ url: "/cover.png", width: 1200, height: 630 }] },
 * };
 * ```
 */
export interface Metadata extends Fields {
  title?: string | TitleTemplate;
}

/**
 * The metadata of a route, with those of its layouts.
 * @example
 * ```ts
 * export async function generateMetadata(
 *   _ctx: Ctx,
 *   parent: Promise<ResolvedMetadata>,
 * ): Promise<Metadata> {
 *   const { description } = await parent;
 *   return { title: "Offers", description: `Offers. ${description ?? ""}` };
 * }
 * ```
 */
export interface ResolvedMetadata extends Fields {
  title?: string;
  /** The form of the titles below. */
  template?: string;
}

const PLACE = "%s";

function titled(title: string, template: string | undefined): string {
  // A title may have what `replace` would read as a part of the match.
  return template === undefined ? title : template.split(PLACE).join(title);
}

/** What is inside a layout whose metadata are `outer`, when it gives `own`. */
export function mergedMetadata(outer: ResolvedMetadata, own: Metadata): ResolvedMetadata {
  const { title, alternates, openGraph, twitter } = own;
  // The title is written again below, for it may be a form of titles.
  const fields: Fields = own;
  const merged: ResolvedMetadata = { ...outer, ...fields };
  if (typeof title === "object") {
    merged.title = titled(title.default, outer.template);
    merged.template = title.template;
  } else if (title !== undefined) {
    merged.title = titled(title, outer.template);
  }
  if (alternates !== undefined) {
    merged.alternates = { ...outer.alternates, ...alternates };
  }
  if (openGraph !== undefined) {
    merged.openGraph = { ...outer.openGraph, ...openGraph };
  }
  if (twitter !== undefined) {
    merged.twitter = { ...outer.twitter, ...twitter };
  }
  return merged;
}
