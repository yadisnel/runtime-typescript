// The part of the router of `src/routes/` that is the same in every project (`contracts/router.md`). The compiler
// writes the rest, with the tree and the handlers.
import { elementAt } from "../lang/native.ts";
import { beacons } from "./beacons.ts";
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

/** The segment of the pattern for the parts of a sitemap, and what its star is among. */
const SITEMAP_PART = "sitemap-*.xml";
const [BEFORE_PART = "", AFTER_PART = ""] = SITEMAP_PART.split("*");

/** Whether `segment` is that of a part of a sitemap, such as `sitemap-2.xml`. */
function isSitemapPart(segment: string): boolean {
  if (!segment.startsWith(BEFORE_PART) || !segment.endsWith(AFTER_PART)) {
    return false;
  }
  const number = segment.slice(BEFORE_PART.length, -AFTER_PART.length);
  return number !== "" && [...number].every((digit) => digit >= "0" && digit <= "9");
}

/** The place after the segment `name`, or -1. */
function placeAfter(place: Place, name: string): number {
  const own = placeOf(place, name);
  return own === NONE && isSitemapPart(name) ? placeOf(place, SITEMAP_PART) : own;
}

/** The place after the static segment `name`, or -1. */
function placeOf(place: Place, name: string): number {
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
  // `/about/` is `/about`: the server has redirected the one that `routing.trailing_slash` does not want.
  if (segment === "" && from === segments.length - 1 && place.route !== NONE) {
    return { route: place.route, values: [] };
  }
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

/** The place that a path without a route is of: the one with most of its segments, a static one first. */
function nearest(tree: readonly Place[], segments: readonly string[], root: number): number {
  let places = [root];
  let found = root;
  for (const segment of segments) {
    const before = places.map((at) => elementAt(tree, at));
    const fixed = before.map((place) => placeAfter(place, segment));
    const others = segment === "" ? [] : before.map((place) => place.parameter);
    places = [...fixed, ...others].filter((at) => at !== NONE);
    const [first] = places;
    if (first === undefined) {
      return found;
    }
    found = first;
  }
  return found;
}

/** The middleware around a path without a route. */
export function scopeOf(tree: readonly Place[], segments: readonly string[], root = 0): number {
  return elementAt(tree, nearest(tree, segments, root)).scope;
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

/** The pages of the errors 401, 403 and 404 that no page throws. A number is -1 where there is none. */
export interface Refusals {
  /** Those around the paths that end in each place of the tree without a route. */
  readonly places: readonly number[];
  /** Those around each route. */
  readonly routes: readonly number[];
  /** The errors that each of them has a page for. */
  readonly statuses: readonly (readonly number[])[];
  readonly answer: (ctx: Ctx, covers: number, error: Error) => Promise<Response>;
}

function takesHtml(request: Request): boolean {
  const accept = request.headers.get("accept");
  return accept === null || accept.includes("text/html") || accept.includes("*/*");
}

/** Calls `inner`, and answers with the page `covers` of `refusals` for an error that has one. */
export async function guarded(
  ctx: Ctx,
  refusals: Refusals,
  covers: number,
  inner: () => Promise<Response>,
): Promise<Response> {
  try {
    return await inner();
  } catch (error) {
    const statuses = covers === NONE ? [] : elementAt(refusals.statuses, covers);
    if (error instanceof HttpError && statuses.includes(error.status) && takesHtml(ctx.req)) {
      return await refusals.answer(ctx, covers, error);
    }
    throw error;
  }
}

/** Calls `inner` inside the middleware of a scope. */
type Within = (ctx: Ctx, scope: number, inner: () => Promise<Response>) => Promise<Response>;

/** The application of some routes. Those of the host of a request go before those for any host. */
export function routed(
  { hosts, tree, routes }: Routes,
  answer: Answer,
  within: Within,
  refusals?: Refusals,
): Application {
  const refusing = (
    ctx: Ctx,
    covers: (own: Refusals) => number,
    inner: () => Promise<Response>,
  ): Promise<Response> =>
    refusals === undefined ? inner() : guarded(ctx, refusals, covers(refusals), inner);
  const rootOf = (ctx: Ctx): number =>
    hosts.find(({ name }) => name === ctx.url.hostname)?.root ?? 0;
  const foundIn = (segments: readonly string[], root: number): Found | undefined => {
    const own = find(tree, segments, root);
    return own === undefined && root !== 0 ? find(tree, segments) : own;
  };
  return {
    takesBodies$: true,
    async fetch(req: Request, ctx: Ctx): Promise<Response> {
      ctx.kind$ = "middleware";
      const { pathname } = ctx.url;
      const root = rootOf(ctx);
      const beacon = beacons.get(pathname);
      if (beacon !== undefined) {
        return await beacon(ctx, (path) => {
          const page = foundIn(segmentsOf(path), root);
          return page === undefined ? "" : elementAt(routes, page.route).pattern;
        });
      }
      const segments = segmentsOf(pathname);
      const found = foundIn(segments, root);
      if (found === undefined) {
        const place = nearest(tree, segments, root);
        const covers = (own: Refusals): number => elementAt(own.places, place);
        const missing = async (): Promise<Response> => {
          throw new HttpError(NOT_FOUND, "Not Found");
        };
        return await refusing(ctx, covers, () =>
          within(ctx, elementAt(tree, place).scope, () => refusing(ctx, covers, missing)));
      }
      const { pattern, methods, scope } = elementAt(routes, found.route);
      ctx.route$(pattern, found.values);
      const method = methodFor(methods, req.method);
      return method === undefined
        ? await within(ctx, scope, async () => withoutHandler(methods, req.method))
        : await refusing(
            ctx,
            (own) => elementAt(own.routes, found.route),
            () => answer(ctx, found.route, method, found.values),
          );
    },
    around: (ctx, inner) => within(ctx, scopeOf(tree, []), inner),
  };
}

/** The name of each of `values`: a catch-all, which `names` marks with `*` and has at the end, has all that are left. */
export function namesOf(names: readonly string[], values: readonly string[]): string[] {
  return values.map((_, place) => {
    const name = elementAt(names, Math.min(place, names.length - 1));
    return name.startsWith("*") ? name.slice(1) : name;
  });
}

/** The context with the parameters that a handler declares, made of the texts `values`. */
export function ofRoute<P extends object, S extends object>(
  ctx: Ctx<object, S>,
  names: readonly string[],
  values: readonly string[],
): Ctx<P, S> {
  const last = names.length - 1;
  ctx.rest$ = names.at(last)?.startsWith("*") === true ? values.slice(last) : undefined;
  return ctx.with$(parametersOf<P>(names, values));
}

/** Calls `handler` with the parameters that it declares, made of the texts `values`. */
export async function called<P extends object, S extends object>(
  ctx: Ctx<object, S>,
  handler: (ctx: Ctx<P, S>) => Promise<Response> | Response,
  names: readonly string[],
  values: readonly string[],
): Promise<Response> {
  return await answered(ctx, ofRoute<P, S>(ctx, names, values), handler);
}

/** Calls `handler` with `own`, the context of the route for the request of `ctx`, once the whole body is here. */
export async function answered<P extends object, S extends object>(
  ctx: Ctx<object, S>,
  own: Ctx<P, S>,
  handler: (ctx: Ctx<P, S>) => Promise<Response> | Response,
): Promise<Response> {
  const arriving = ctx.whole$();
  if (arriving !== undefined) {
    await arriving;
  }
  ctx.kind$ = "endpoint";
  const response = await handler(own);
  // An error that comes now is of the middleware around it.
  ctx.kind$ = "middleware";
  return response;
}

/** The parameters of a path as a `P`. A text that is no value of its type is an address that does not exist. */
export function parametersOf<P extends object>(
  names: readonly string[],
  values: readonly string[],
): P {
  try {
    return madeOfTexts<P>(namesOf(names, values), values);
  } catch (error) {
    if (error instanceof ValidationError) {
      throw new HttpError(NOT_FOUND, "Not Found", { cause: error });
    }
    throw error;
  }
}
