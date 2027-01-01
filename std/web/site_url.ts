// The addresses of a site in its metadata, its sitemap and its `robots.txt`.

import type { HashMap } from "../collections/structures/hashmap.ts";
import { programSetting } from "./native.ts";

/** What is before every address that the browser sees, and the program does not. */
const BASE = programSetting("routing.base_path").replace(/\/+$/, "");
/** How the addresses of the assets begin, which have it already. */
const ASSETS = `${BASE}/_a/`;

/** `given` as the browser sees it, when it is a path of the program. */
function placed(given: string | URL): string | URL {
  const isPath = typeof given === "string" && /^\/(?![/\\])/.test(given);
  return isPath && !given.startsWith(ASSETS) ? BASE + given : given;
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
