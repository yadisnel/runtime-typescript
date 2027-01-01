// The addresses of a site in its metadata, its sitemap and its `robots.txt`.

import type { HashMap } from "../collections/structures/hashmap.ts";
import { BASE } from "./base_path.ts";
import { underBase } from "./under_base.ts";

/** `given` as the browser sees it, when it is a path of the program. */
function placed(given: string | URL): string | URL {
  const isPath = typeof given === "string" && /^\/(?![/\\])/.test(given);
  return isPath ? underBase(given, BASE) : given;
}

/** `given` as a whole URL, which is under `routing.base_path` when it is a path. It is of HTTP or of HTTPS. */
export function siteUrl(given: string | URL, site: URL): URL {
  const url = new URL(placed(given), site);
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
