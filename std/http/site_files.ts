// What answers for `sitemap.ts`, `robots.ts` and `manifest.ts` of `src/routes/`. Only the router uses it.
// @internal

import { cached } from "../cache/data.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import { MANIFEST_TYPE, manifestText, type WebAppManifest } from "../web/manifest.ts";
import type { Metadata } from "../web/metadata.ts";
import { type RobotsRules, robotsText } from "../web/robots.ts";
import { siteUrl } from "../web/site_url.ts";
import { type SitemapEntry, sitemapFiles } from "../web/sitemap.ts";

const NOT_FOUND = 404;
const SITEMAP = "/sitemap.xml";
const SITEMAP_TYPE = "application/xml; charset=utf-8";
const ROBOTS_TYPE = "text/plain; charset=utf-8";
/** Five minutes, the time for which the default life of the cache asks nobody. */
const CACHE_CONTROL = "public, max-age=300";

type Handler = (ctx: Ctx) => Promise<Response>;

function answer(text: string, type: string): Response {
  return new Response(text, {
    headers: [["content-type", type], ["cache-control", CACHE_CONTROL]],
  });
}

/** A page of Markdown or MDX, which the sitemap has when its function does not give it. */
export interface TextPage {
  readonly path: string;
  readonly metadata?: Metadata;
}

function withPages(entries: SitemapEntry[], pages: readonly TextPage[], site: URL): SitemapEntry[] {
  const pathOf = (url: string) => siteUrl(url, site).pathname;
  const given = new Set(entries.map(({ url }) => pathOf(url)));
  const others = pages.filter(({ path, metadata }) =>
    metadata?.robots?.index !== false && !given.has(pathOf(path)));
  return [...entries, ...others.map(({ path }): SitemapEntry => ({ url: path }))];
}

/** The default export of `sitemap.ts` as a handler of `/sitemap.xml` and of its parts. */
export function sitemap(
  make: () => Promise<SitemapEntry[]> | SitemapEntry[],
  pages: readonly TextPage[] = [],
): Handler {
  const files = cached(async (site: string) => {
    const address = new URL(site);
    const made = sitemapFiles(withPages(await make(), pages, address), address);
    return made.map(({ path, xml }): [string, string] => [path, xml]);
  });
  return async ({ url }) => {
    const all = await files(url.origin);
    const found = all.find(([path]) => path === url.pathname);
    if (found === undefined) {
      throw new HttpError(NOT_FOUND, "Not Found");
    }
    return answer(found[1], SITEMAP_TYPE);
  };
}

/**
 * The names of the parts of a sitemap with more than one file, each one as the parameters of an address, for a build that
 * writes them. Without a `site` there is none: the build says so of `/sitemap.xml`.
 */
export async function sitemapParts(
  site: string,
  make: () => Promise<SitemapEntry[]> | SitemapEntry[],
  pages: readonly TextPage[] = [],
): Promise<string[][]> {
  if (site === "") {
    return [];
  }
  const address = new URL(site);
  const files = sitemapFiles(withPages(await make(), pages, address), address);
  return files.filter(({ path }) => path !== SITEMAP).map(({ path }) => [path.slice(1)]);
}

/** The default export of `robots.ts` as a handler of `/robots.txt`. */
export function robots(make: () => Promise<RobotsRules> | RobotsRules): Handler {
  const text = cached(async (site: string) => robotsText(await make(), new URL(site)));
  return async ({ url }) => answer(await text(url.origin), ROBOTS_TYPE);
}

/** The default export of `manifest.ts` as a handler of `/manifest.webmanifest`. */
export function manifest(make: () => Promise<WebAppManifest> | WebAppManifest): Handler {
  const text = cached(async () => manifestText(await make()));
  return async () => answer(await text(), MANIFEST_TYPE);
}
