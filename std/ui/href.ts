// The addresses of the routes of the program, with their types.
import type { HashMap } from "../collections/structures/hashmap.ts";
import { retyped } from "../lang/native.ts";
import type { ParamsOf, RoutePath, RoutePattern, RouteValue } from "./routes.ts";

/** An address of the program: the path of one of its routes, with a query or a fragment if it has them. */
export type TypedHref = RoutePath | `${RoutePath}?${string}` | `${RoutePath}#${string}`;

/** The text of a segment that has to be there: an empty one, `.` and `..` would make the address of another route. */
function segment(name: string, value: RouteValue): string {
  const text = String(value);
  if (text === "" || text === "." || text === "..") {
    throw new TypeError(`The parameter '${name}' is '${text}', which is no segment of a path`);
  }
  return encodeURIComponent(text);
}

/** The text of the parameter `name` of a pattern, which is a list when `isRest`. */
function filled(name: string, isRest: boolean, given: ReadonlyMap<string, unknown>): string {
  const value = given.get(name);
  if (isRest) {
    if (!Array.isArray(value) || value.length === 0) {
      throw new TypeError(`The parameter '${name}' needs a list with one segment at least`);
    }
    return value.map((one: unknown) => segment(name, String(one))).join("/");
  }
  if (value === undefined) {
    throw new TypeError(`The parameter '${name}' has no value`);
  }
  return segment(name, String(value));
}

/**
 * The address of the route `pattern` with its parameters, each one encoded, and with `query` behind it.
 *
 * @example
 * ```ts
 * console.log(href("/blog/:slug", { slug: "a post" })); // /blog/a%20post
 * ```
 */
export function href<P extends RoutePattern>(
  pattern: P,
  params: ParamsOf<P>,
  query?: HashMap<string, string | i64>,
): TypedHref {
  const given = new Map<string, unknown>(Object.entries(params));
  const segments = String(pattern).split("/").map((part) => {
      const isRest = part.startsWith("*");
      return isRest || part.startsWith(":") ? filled(part.slice(1), isRest, given) : part;
    });
  let address = segments.join("/");
  if (query !== undefined && query.size > 0) {
    const search = new URLSearchParams();
    for (const [name, value] of query) {
      search.append(name, String(value));
    }
    // A map has no order, and the same address has to be the same text for the caches.
    search.sort();
    address += `?${search.toString()}`;
  }
  return retyped<string, TypedHref>(address);
}
