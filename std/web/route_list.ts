// The routes that a program writes in its code, for an application without `src/routes/`. They are found in the same
// tree and answered with the same rules as those of the files.
import { elementAt } from "../lang/native.ts";
import type { Ctx } from "./context.ts";
import { HttpError } from "./http_error.ts";
import { type Middleware, through } from "./middleware.ts";
import { namesIn, treeOf } from "./patterns.ts";
import { answered, ofRoute, routed } from "./router.ts";
import type { Application } from "./serve.ts";

/** What `routed` calls the middleware of: a path without a route, which is in every place of the tree, and a route. */
const WITHOUT_ROUTE = 0;
const OF_ROUTE = 1;

/** What answers a request: a function of its context. */
export type Handler<P extends object = object, S extends object = object> = (ctx: Ctx<P, S>) =>
  | Promise<Response>
  | Response;

/** What answers a request that ended with an error. */
export type ErrorHandler = (error: Error, ctx: Ctx) => Promise<Response> | Response;

/** The handlers of a route, by their methods. `GET` answers a `HEAD` too, without its body, when there is no other. */
export interface MethodHandlers<P extends object = object> {
  readonly GET?: Handler<P>;
  readonly HEAD?: Handler<P>;
  readonly POST?: Handler<P>;
  readonly PUT?: Handler<P>;
  readonly PATCH?: Handler<P>;
  readonly DELETE?: Handler<P>;
  readonly OPTIONS?: Handler<P>;
}

/** The name in a segment that begins with `Mark`. */
type NameIn<Segment, Mark extends string> = Segment extends `${Mark}${infer Name}` ? Name : never;
/** The names in the segments of `Pattern` that begin with `Mark`. */
type NamesIn<Pattern, Mark extends string> = Pattern extends `${infer Segment}/${infer Rest}`
  ? NameIn<Segment, Mark> | NamesIn<Rest, Mark>
  : NameIn<Pattern, Mark>;

/**
 * The parameters of a pattern: a text for `:id`, and the list of the segments for `*path`.
 * @example
 * ```ts
 * const photo = (ctx: Ctx<PatternParams<"/albums/:album/*path">>): Response =>
 *   ctx.text(`${ctx.params.album}: ${ctx.params.path.join("/")}`);
 * ```
 */
export type PatternParams<Pattern extends string> = {
  [Name in NamesIn<Pattern, "*" | ":">]: Name extends NamesIn<Pattern, "*"> ? string[] : string;
};

/** The parameters of a route: those of its pattern `T`, or the object `T` itself. */
type ParamsOf<T extends object | string> = T extends string
  ? PatternParams<T>
  : T extends object
  ? T
  : never;

/** A route that `route` made, for the list of `router`. */
export interface RouteDef {
  readonly pattern: string;
  /** The methods that it has a handler for. */
  readonly methods: readonly string[];
  /**
   * Answers with the handler of `method`. `missing` answers when `values`, the texts of the parameters, are not of
   * their types.
   * @internal
   */
  readonly answer$: (
    ctx: Ctx,
    method: string,
    values: readonly string[],
    missing: Handler | undefined,
  ) => Promise<Response>;
}

/**
 * What goes around the routes of `router`.
 * @example
 * ```ts
 * const failed: ErrorHandler = (error, ctx) => ctx.json({ error: error.message }, { status: 500 });
 * const options: RouterOptions = { onError: failed };
 * const app = router([route("/", { GET: (ctx) => ctx.text("hello") })], options);
 * ```
 */
export interface RouterOptions {
  /** The steps around every answer, those to paths without a route too. The first one runs first. */
  readonly middleware?: readonly Middleware[];
  /** What answers the paths without a route, in place of an empty 404. */
  readonly notFound?: Handler;
  /**
   * What answers a request whose handler or middleware throws, and those that the router refuses, such as one with a
   * method that the route does not have (an `HttpError` with the status 405). The error goes to no log.
   */
  readonly onError?: ErrorHandler;
}

/** The application of some routes, for `serve` or for the default export of `src/main.ts`. */
export interface Router extends Application {
  fetch(req: Request, ctx: Ctx): Promise<Response>;
}

/**
 * Makes a route. The segments of `pattern` are texts, parameters as `:id` and, at the end, a catch-all as `*path`,
 * whose value is the list of the segments that are left. The parameters are texts, unless the type argument gives them
 * others: `route<{ id: i64 }>("/users/:id", …)`. A pattern that is wrong throws a `TypeError` with the code
 * `ERR_ROUTE_PATTERN`.
 * @example
 * ```ts
 * const user = route("/users/:id", { GET: (ctx) => ctx.text(`user ${ctx.params.id}`) });
 * const page = route<{ number: i32 }>("/pages/:number", {
 *   GET: (ctx) => ctx.json({ next: ctx.params.number + 1 }),
 * });
 * ```
 */
export function route<T extends object | string>(
  pattern: T extends string ? T : string,
  handlers: MethodHandlers<ParamsOf<T>>,
): RouteDef {
  const names = namesIn(pattern);
  const { GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS } = handlers;
  const all: [string, Handler<ParamsOf<T>> | undefined][] = [
    ["GET", GET],
    ["HEAD", HEAD],
    ["POST", POST],
    ["PUT", PUT],
    ["PATCH", PATCH],
    ["DELETE", DELETE],
    ["OPTIONS", OPTIONS],
  ];
  const methods: string[] = [];
  const own: Handler<ParamsOf<T>>[] = [];
  for (const [method, handler] of all) {
    if (handler !== undefined) {
      methods.push(method);
      own.push(handler);
    }
  }
  return {
    pattern,
    methods,
    answer$: async (ctx, method, values, missing) => {
      let given: Ctx<ParamsOf<T>>;
      try {
        given = ofRoute<ParamsOf<T>, object>(ctx, names, values);
      } catch (error) {
        if (missing !== undefined && error instanceof HttpError) {
          return await missing(ctx);
        }
        throw error;
      }
      return await answered(ctx, given, elementAt(own, methods.indexOf(method)));
    },
  };
}

/**
 * Makes an application of `routes`. A segment of text goes before a parameter, and a parameter before a catch-all, so
 * the order of the list does not matter. Two routes for the same paths throw a `TypeError` with the code
 * `ERR_ROUTE_DUPLICATE`.
 * @example
 * ```ts
 * async function answerOf(ctx: Ctx): Promise<string> {
 *   const app = router(
 *     [
 *       route("/", { GET: (own) => own.text("hello") }),
 *       route("/files/*path", { GET: (own) => own.text(own.params.path.join(" / ")) }),
 *     ],
 *     { notFound: (own) => own.text("nothing here", { status: 404 }) },
 *   );
 *   const answer = await app.fetch(new Request("http://localhost/files/a/b"), ctx);
 *   return await answer.text(); // a / b
 * }
 * ```
 */
export function router(
  routes: readonly RouteDef[],
  { middleware = [], notFound, onError }: RouterOptions = {},
): Router {
  const inside = (ctx: Ctx, inner: (ctx: Ctx) => Promise<Response>): Promise<Response> =>
    through(ctx, middleware, inner);
  const missing = notFound === undefined
    ? undefined
    : (ctx: Ctx): Promise<Response> => answered(ctx, ctx, notFound);
  const app = routed(
    {
      hosts: [],
      tree: treeOf(routes.map(({ pattern }) => pattern)),
      routes: routes.map(({ pattern, methods }) => ({ pattern, methods, scope: OF_ROUTE })),
    },
    (ctx, at, method, values) =>
      inside(ctx, (own) => elementAt(routes, at).answer$(own, method, values, missing)),
    (ctx, scope, inner) =>
      inside(ctx, scope === WITHOUT_ROUTE && missing !== undefined ? missing : inner),
  );
  return {
    takesBodies$: true,
    fetch: async (req, ctx) => {
      try {
        return await app.fetch(req, ctx);
      } catch (error) {
        if (onError === undefined) {
          throw error;
        }
        return await onError(error instanceof Error ? error : new Error(String(error)), ctx);
      }
    },
    around: inside,
  };
}
