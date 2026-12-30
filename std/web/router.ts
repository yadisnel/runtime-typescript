// The part of the router of `src/routes/` that is the same in every project (033 `contracts/router.md`). The compiler
// writes the rest, with the tree and the handlers.
import { elementAt } from "../lang/native.ts";
import type { Ctx } from "./context.ts";
import { HttpError } from "./http_error.ts";
import type { Application } from "./serve.ts";
import { madeOfTexts, ValidationError } from "./texts.ts";

const BAD_REQUEST = 400;
const NO_CONTENT = 204;
const NOT_FOUND = 404;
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
  /** The middleware around the paths that end here without a route. */
  readonly scope: number;
}

export interface Route {
  /** The path that it is for, such as `/users/:id`. */
  readonly pattern: string;
  /** The methods that it exports. */
  readonly methods: readonly string[];
  /** The middleware around its handlers. */
  readonly scope: number;
}

/** The routes that are only for the requests of one host. */
export interface Host {
  /** The host as a URL has it, without its port. */
  readonly name: string;
  /** Their first place in the tree. */
  readonly root: number;
}

/** What the files of `src/routes/` give. */
export interface Routes {
  readonly hosts: readonly Host[];
  /** The places of all the routes. The first one is the root of the routes for any host. */
  readonly tree: readonly Place[];
  readonly routes: readonly Route[];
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

/** The segments of `path`, the one of a URL. */
export function segmentsOf(path: string): string[] {
  return path === "/" ? [] : path.slice(1).split("/").map(decoded);
}

/** The route of a path in `tree` from the place `root` on. */
export function find(tree: readonly Place[], segments: readonly string[], root = 0):
  | Found
  | undefined {
  return findFrom(tree, root, segments, 0);
}

/** The middleware around a path without a route: that of the place with most of its segments, a static one first. */
export function scopeOf(tree: readonly Place[], segments: readonly string[], root = 0): number {
  let places = [elementAt(tree, root)];
  let { scope } = elementAt(places, 0);
  for (const segment of segments) {
    const fixed = places.map((place) => placeAfter(place, segment));
    const others = segment === "" ? [] : places.map((place) => place.parameter);
    places = [...fixed, ...others].filter((at) => at !== NONE).map((at) => elementAt(tree, at));
    const [first] = places;
    if (first === undefined) {
      return scope;
    }
    ({ scope } = first);
  }
  return scope;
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

/** Calls the handler of the route `route` for `method`, with the values of its parameters. */
type Answer = (ctx: Ctx, route: number, method: string, values: readonly string[]) => Promise<
  Response
>;

/** Calls `inner` inside the middleware of a scope. */
type Within = (ctx: Ctx, scope: number, inner: () => Promise<Response>) => Promise<Response>;

/** The application of some routes. Those of the host of a request go before those for any host. */
export function routed(
  { hosts, tree, routes }: Routes,
  answer: Answer,
  within: Within,
): Application {
  return {
    takesBodies$: true,
    async fetch(req: Request, ctx: Ctx): Promise<Response> {
      ctx.kind$ = "middleware";
      const segments = segmentsOf(ctx.url.pathname);
      const root = hosts.find(({ name }) => name === ctx.url.hostname)?.root ?? 0;
      const own = find(tree, segments, root);
      const found = own === undefined && root !== 0 ? find(tree, segments) : own;
      if (found === undefined) {
        return await within(ctx, scopeOf(tree, segments, root), async () => {
          throw new HttpError(NOT_FOUND, "Not Found");
        });
      }
      const { pattern, methods, scope } = elementAt(routes, found.route);
      ctx.route$(pattern);
      const method = methodFor(methods, req.method);
      return method === undefined
        ? await within(ctx, scope, async () => withoutHandler(methods, req.method))
        : await answer(ctx, found.route, method, found.values);
    },
    around: (ctx, inner) => within(ctx, scopeOf(tree, []), inner),
  };
}

/** The name of each of `values`: a catch-all, which `names` marks with `*` and has at the end, has all that are left. */
function namesOf(names: readonly string[], values: readonly string[]): string[] {
  return values.map((_, place) => {
    const name = elementAt(names, Math.min(place, names.length - 1));
    return name.startsWith("*") ? name.slice(1) : name;
  });
}

/** Calls `handler` with the parameters that it declares, made of the texts `values`. */
export async function called<P extends object, S extends object>(
  ctx: Ctx<object, S>,
  handler: (ctx: Ctx<P, S>) => Promise<Response> | Response,
  names: readonly string[],
  values: readonly string[],
): Promise<Response> {
  const last = names.length - 1;
  ctx.rest$ = names.at(last)?.startsWith("*") === true ? values.slice(last) : undefined;
  const params = parametersOf<P>(names, values);
  const arriving = ctx.whole$();
  if (arriving !== undefined) {
    await arriving;
  }
  ctx.kind$ = "endpoint";
  const response = await handler(ctx.with$(params));
  // An error that comes now is of the middleware around it.
  ctx.kind$ = "middleware";
  return response;
}

/** A text that is no value of its type is an address that does not exist. */
function parametersOf<P extends object>(names: readonly string[], values: readonly string[]): P {
  try {
    return madeOfTexts<P>(namesOf(names, values), values);
  } catch (error) {
    if (error instanceof ValidationError) {
      throw new HttpError(NOT_FOUND, "Not Found", { cause: error });
    }
    throw error;
  }
}
