// The part of the router of `src/routes/` that is the same in every project (033 `contracts/router.md`). The compiler
// writes the rest, with the tree and the handlers.
import { elementAt } from "../lang/native.ts";
import { HttpError } from "./http_error.ts";

const BAD_REQUEST = 400;
const NO_CONTENT = 204;
const NOT_ALLOWED = 405;
const NONE = -1;
const METHODS = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

/** A place of the decision tree: what may come after the segments that lead to it. A number is -1 for what it lacks. */
export interface Place {
  /** The route that ends here. */
  readonly route: number;
  /** The static segments, in the order of `<`, and the place after each one. */
  readonly fixed: readonly string[];
  readonly after: readonly number[];
  /** The place after a segment of any text. */
  readonly parameter: number;
  /** The route that takes all the segments left. */
  readonly rest: number;
}

export interface Found {
  readonly route: number;
  /** The text of each parameter, in the order of the pattern; a catch-all has one for each of its segments. */
  readonly values: readonly string[];
}

function decoded(segment: string): string {
  if (!segment.includes("%")) {
    return segment;
  }
  try {
    return decodeURIComponent(segment);
  } catch (error) {
    const options = error instanceof Error ? { cause: error } : {};
    throw new HttpError(BAD_REQUEST, "The path has a '%' that encodes nothing", options);
  }
}

/** The place after the segment `name`, or -1. */
function placeAfter(place: Place, name: string): number {
  let first = 0;
  let last = place.fixed.length;
  while (first < last) {
    const middle = Math.floor((first + last) / 2);
    const own = elementAt(place.fixed, middle);
    if (own === name) {
      return elementAt(place.after, middle);
    }
    if (own < name) {
      first = middle + 1;
    } else {
      last = middle;
    }
  }
  return NONE;
}

/** Goes from the place `at` over the segments from `from` on. Each place of the tree is looked at once at most. */
function findFrom(tree: readonly Place[], at: number, segments: readonly string[], from: number):
  | Found
  | undefined {
  const place = elementAt(tree, at);
  if (from === segments.length) {
    return place.route === NONE ? undefined : { route: place.route, values: [] };
  }
  const segment = elementAt(segments, from);
  const fixed = placeAfter(place, segment);
  const found = fixed === NONE ? undefined : findFrom(tree, fixed, segments, from + 1);
  if (found !== undefined) {
    return found;
  }
  // An empty segment is the value of no parameter.
  if (place.parameter !== NONE && segment !== "") {
    const other = findFrom(tree, place.parameter, segments, from + 1);
    if (other !== undefined) {
      return { route: other.route, values: [segment, ...other.values] };
    }
  }
  return place.rest === NONE ? undefined : { route: place.rest, values: segments.slice(from) };
}

/** The route of `path`, the one of a URL, where the first place of `tree` is its root. */
export function find(tree: readonly Place[], path: string): Found | undefined {
  const segments = path === "/" ? [] : path.slice(1).split("/").map(decoded);
  return findFrom(tree, 0, segments, 0);
}

/** Which of the methods that a route exports answers `method`: its own, or `GET` for a `HEAD`. */
export function methodFor(exported: readonly string[], method: string): string | undefined {
  if (exported.includes(method)) {
    return method;
  }
  return method === "HEAD" && exported.includes("GET") ? "GET" : undefined;
}

/** The answer of a route to a method that it does not export. */
export function withoutHandler(exported: readonly string[], method: string): Response {
  const isAllowed = (name: string): boolean =>
    name === "OPTIONS" || methodFor(exported, name) !== undefined;
  const allow = METHODS.filter(isAllowed).join(", ");
  if (method === "OPTIONS") {
    return new Response(null, { status: NO_CONTENT, headers: [["allow", allow]] });
  }
  throw new HttpError(
    NOT_ALLOWED,
    `The method ${method} is not one of ${allow}`,
    { headers: [["allow", allow]] },
  );
}
