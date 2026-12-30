// `robots.ts`: the text of `/robots.txt` (068 FR-004, RFC 9309).

import { siteUrl } from "./site_url.ts";

/** What some robots may read. */
export interface RobotsRule {
  /** The names of the robots, or `*` for those that no other rule names. */
  userAgent?: string | string[];
  allow?: string | string[];
  disallow?: string | string[];
  /** The seconds between two requests, for the robots that read it. */
  crawlDelay?: number;
}

/**
 * What the robots can visit, which `robots.ts` gives.
 * @example
 * ```ts
 * export default function robots(): RobotsRules {
 *   return { rules: { userAgent: "*", disallow: "/admin" }, sitemap: "/sitemap.xml" };
 * }
 * ```
 */
export interface RobotsRules {
  rules: RobotsRule | RobotsRule[];
  /** The URLs of the sitemaps, or paths of the site. */
  sitemap?: string | string[];
}

const NAME = /^(?:\*|[\w-]+)$/;
/** A path with a `#` would end in a comment, and one with a space or a control character is cut or starts a line. */
const PATH = /^\/[^#\s\u0000-\u001f\u007f]*$/;

function isList<T>(given: T | readonly T[]): given is readonly T[] {
  return Array.isArray(given);
}

/** The items of a field that takes one or several. */
function several<T>(given: T | readonly T[] | undefined): readonly T[] {
  if (given === undefined) {
    return [];
  }
  return isList(given) ? given : [given];
}

function checked(text: string, form: RegExp, what: string): string {
  if (!form.test(text)) {
    throw new TypeError(`${JSON.stringify(text)} is not ${what} of robots.txt`);
  }
  return text;
}

function groupOf(rule: RobotsRule): string {
  const { userAgent = "*", allow, disallow, crawlDelay } = rule;
  const allowed = several(allow).map((path) => `Allow: ${checked(path, PATH, "a path")}`);
  const refused = several(disallow).map((path) => `Disallow: ${checked(path, PATH, "a path")}`);
  const lines = [
    ...several(userAgent).map(
      (name) => `User-agent: ${checked(name, NAME, "the name of a robot")}`,
    ),
    ...allowed,
    ...refused,
    // A group needs a rule, and this one refuses nothing.
    ...(allowed.length + refused.length === 0 ? ["Disallow:"] : []),
  ];
  if (crawlDelay !== undefined) {
    if (!(crawlDelay >= 0 && Number.isFinite(crawlDelay))) {
      throw new RangeError(`${crawlDelay} is not a number of seconds between two requests`);
    }
    lines.push(`Crawl-delay: ${crawlDelay}`);
  }
  return `${lines.join("\n")}\n`;
}

/** The text of `/robots.txt`. */
export function robotsText({ rules, sitemap }: RobotsRules, site: URL): string {
  const groups = several(rules).map(groupOf);
  const maps = several(sitemap).map((url) => `Sitemap: ${siteUrl(url, site).href}\n`);
  return [...groups, ...(maps.length === 0 ? [] : [maps.join("")])].join("\n");
}
