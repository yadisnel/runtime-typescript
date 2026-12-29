// The addresses of a site in its metadata, its sitemap and its `robots.txt` (068 FR-002, FR-004).

/** `given` as a whole URL, from the address of the site when it is a path. It is of HTTP or of HTTPS. */
export function siteUrl(given: string | URL, site: URL): URL {
  const url = new URL(given, site);
  if (url.protocol !== "http:" && url.protocol !== "https:") {
    throw new TypeError(`${JSON.stringify(url.href)} is not a URL of HTTP`);
  }
  return url;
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
