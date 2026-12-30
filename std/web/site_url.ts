// The addresses of a site in its metadata, its sitemap and its `robots.txt` (068 FR-002, FR-004).

import type { HashMap } from "../collections/structures/hashmap.ts";

/** `given` as a whole URL, from the address of the site when it is a path. It is of HTTP or of HTTPS. */
export function siteUrl(given: string | URL, site: URL): URL {
  const url = new URL(given, site);
  if (url.protocol !== "http:" && url.protocol !== "https:") {
    throw new TypeError(`${JSON.stringify(url.href)} is not a URL of HTTP`);
  }
  return url;
}

/** The entries of `given` in the order of their names, so that a page is the same text each time. */
export function byName(given: HashMap<string, string> | undefined): [string, string][] {
  const entries = given === undefined ? [] : [...given.entries()];
  return entries.sort(([a], [b]) => (a < b ? -1 : 1));
}

function isList<T>(given: T | readonly T[]): given is readonly T[] {
  return Array.isArray(given);
}

/** The items of a field that takes one or several. */
export function several<T>(given: T | readonly T[] | undefined): readonly T[] {
  if (given === undefined) {
    return [];
  }
  return isList(given) ? given : [given];
}
