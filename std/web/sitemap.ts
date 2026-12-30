// `sitemap.ts`: the sitemap of a site in the format of sitemaps.org (068 FR-004).

import { bytesInText } from "../bytes/native.ts";
import type { HashMap } from "../collections/structures/hashmap.ts";
import { escapeHtml } from "../text/html.ts";
import { Timestamp } from "../time/timestamp.ts";
import { byName, siteUrl } from "./site_url.ts";

/** How often a page of a sitemap changes. */
export type ChangeFrequency =
  | "always"
  | "hourly"
  | "daily"
  | "weekly"
  | "monthly"
  | "yearly"
  | "never";

/**
 * A page of the site.
 * @example
 * ```ts
 * export default function sitemap(): SitemapEntry[] {
 *   return [{ url: "/" }, { url: "/news", changeFrequency: "daily" }];
 * }
 * ```
 */
export interface SitemapEntry {
  /** A whole URL, or a path of the site. */
  url: string;
  lastModified?: Date | Timestamp;
  changeFrequency?: ChangeFrequency;
  /** From 0 to 1; a search engine takes 0.5 when there is none. */
  priority?: number;
  /** The same page in other languages, by the code of each one. */
  alternates?: { languages?: HashMap<string, string> };
  images?: string[];
}

/** A file to serve. */
interface SitemapFile {
  readonly path: string;
  readonly xml: string;
}

/** The most that a file has, by the protocol. */
interface SitemapLimits {
  readonly entries: number;
  readonly bytes: number;
}

const LIMITS: SitemapLimits = { entries: 50_000, bytes: 50 * 1024 * 1024 };
const MAX_URL = 2047;
const HEAD = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
const SPACE = "http://www.sitemaps.org/schemas/sitemap/0.9";
const OPEN =
  `${HEAD}<urlset xmlns="${SPACE}" xmlns:xhtml="http://www.w3.org/1999/xhtml" ` +
  "xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">\n";
const CLOSE = "</urlset>\n";

function element(name: string, text: string): string {
  return `<${name}>${escapeHtml(text)}</${name}>`;
}

function timeOf(time: Date | Timestamp): string {
  return time instanceof Timestamp ? time.toString() : time.toISOString();
}

function priorityOf(priority: number): string {
  if (!(priority >= 0 && priority <= 1)) {
    throw new RangeError(`The priority of a page is from 0 to 1, and this one is ${priority}`);
  }
  // The schema has no exponents, which a very small number would have.
  return priority.toFixed(2);
}

function placeOf(entry: SitemapEntry, site: URL): string {
  const url = siteUrl(entry.url, site);
  if (url.origin !== site.origin) {
    throw new TypeError(`${url.href} is not a page of ${site.origin}`);
  }
  if (url.href.length > MAX_URL) {
    throw new TypeError(`A URL of a sitemap has ${MAX_URL} characters at most: ${url.href}`);
  }
  return url.href;
}

/** The element of a page, with its parts in the order of the schema. */
function written(entry: SitemapEntry, site: URL): string {
  const { lastModified, changeFrequency, priority, alternates, images = [] } = entry;
  const parts = [element("loc", placeOf(entry, site))];
  if (lastModified !== undefined) {
    parts.push(element("lastmod", timeOf(lastModified)));
  }
  if (changeFrequency !== undefined) {
    parts.push(element("changefreq", changeFrequency));
  }
  if (priority !== undefined) {
    parts.push(element("priority", priorityOf(priority)));
  }
  for (const [language, to] of byName(alternates?.languages)) {
    const href = escapeHtml(siteUrl(to, site).href);
    const code = escapeHtml(language);
    parts.push(`<xhtml:link rel="alternate" hreflang="${code}" href="${href}"/>`);
  }
  for (const image of images) {
    parts.push(`<image:image>${element("image:loc", siteUrl(image, site).href)}</image:image>`);
  }
  return `<url>${parts.join("")}</url>\n`;
}

/** The pages of each file, in order. */
function split(pages: readonly string[], limits: SitemapLimits): string[] {
  const files: string[] = [];
  const room = limits.bytes - OPEN.length - CLOSE.length;
  let file: string[] = [];
  let size = 0;
  for (const page of pages) {
    // Everything out of ASCII is escaped in a URL, but the code of a language may be any text.
    const bytes = Number(bytesInText(page));
    if (file.length > 0 && (file.length === limits.entries || size + bytes > room)) {
      files.push(file.join(""));
      file = [];
      size = 0;
    }
    file.push(page);
    size += bytes;
  }
  return [...files, file.join("")];
}

/** The files that a sitemap needs: `/sitemap.xml`, and its parts when it is an index of them. */
export function sitemapFiles(
  entries: readonly SitemapEntry[],
  site: URL,
  limits: SitemapLimits = LIMITS,
): SitemapFile[] {
  const files = split(entries.map((entry) => written(entry, site)), limits);
  const [only = ""] = files;
  if (files.length === 1) {
    return [{ path: "/sitemap.xml", xml: `${OPEN}${only}${CLOSE}` }];
  }
  const parts = files.map((pages, place) => ({
    path: `/sitemap-${place + 1}.xml`,
    xml: `${OPEN}${pages}${CLOSE}`,
  }));
  const places = parts.map(
    ({ path }) => `<sitemap>${element("loc", new URL(path, site).href)}</sitemap>\n`,
  );
  const index = `${HEAD}<sitemapindex xmlns="${SPACE}">\n${places.join("")}</sitemapindex>\n`;
  return [{ path: "/sitemap.xml", xml: index }, ...parts];
}
