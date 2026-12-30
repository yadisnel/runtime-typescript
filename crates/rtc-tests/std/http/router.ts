// The router of `src/routes/`: the route of a path in a tree, and the answers of a route without a handler.
// The routes and most of the paths are those of `crates/rtc-resolve/tests/route_tree.rs`.
import { Ctx, HttpError } from "rt:http";
import {
  find,
  methodFor,
  type Place,
  routed,
  scopeOf,
  segmentsOf,
  withoutHandler,
} from "rt:web/router";

const ROUTES = [
  "/",
  "/users",
  "/users/new",
  "/users/:id",
  "/users/:id/edit",
  "/users/*rest",
  "/files/*path",
  "/:lang/about",
  "/users/new/:step/last",
];

/** A place where only a route ends. */
function end(route: number): Place {
  return { route, fixed: [], after: [], parameter: -1, rest: -1, scope: -1 };
}

const TREE: Place[] = [
  { route: 0, fixed: ["files", "users"], after: [6, 1], parameter: 7, rest: -1, scope: 0 },
  { route: 1, fixed: ["new"], after: [2], parameter: 3, rest: 5, scope: 1 },
  { route: 2, fixed: [], after: [], parameter: 4, rest: -1, scope: 2 },
  { route: 3, fixed: ["edit"], after: [5], parameter: -1, rest: -1, scope: 3 },
  { route: -1, fixed: ["last"], after: [9], parameter: -1, rest: -1, scope: 4 },
  end(4),
  { route: -1, fixed: [], after: [], parameter: -1, rest: 6, scope: 5 },
  { route: -1, fixed: ["about"], after: [8], parameter: -1, rest: -1, scope: 6 },
  end(7),
  end(8),
];

const PATHS = [
  "/",
  "/users",
  "/users/new",
  "/users/7",
  "/users/7/8",
  "/files/a/b/c.txt",
  "/es/about",
  "/users/new/edit",
  "/users/new/2/last",
  "/users/new/2/first",
  "/users/about",
  "/files",
  "/es",
  "/es/about/us",
  "//about",
  "/users/",
  "/users/7/",
  "/files/a/",
  "/es/",
  "/files/a//b",
  "/users/a%2Fb",
  "/users/%C3%B1",
  "/users/%zz",
  "/users/%ff",
];

function refused(error: unknown): string {
  return error instanceof HttpError ? `${error.status} ${error.headers.get("allow") ?? "-"}` : "another";
}

function found(path: string): string {
  try {
    const route = find(TREE, segmentsOf(path));
    return route === undefined ? "none" : `${ROUTES[route.route]} ${JSON.stringify(route.values)}`;
  } catch (error) {
    return refused(error);
  }
}

/** The number of the place whose middleware is around a path without a route. */
function scoped(path: string): string {
  return `${path} ${scopeOf(TREE, segmentsOf(path))}`;
}

function answered(exported: string[], method: string): string {
  try {
    const answer = withoutHandler(exported, method);
    return `${answer.status} ${answer.headers.get("allow")}`;
  } catch (error) {
    return refused(error);
  }
}

/** The answers of an application whose host `api.test` has `/a`, beside `/a` and `/b` for any host. */
async function ofHosts(): Promise<string[]> {
  const root = (place: number, scope: number): Place => (
    { route: -1, fixed: place === 3 ? ["a"] : ["a", "b"], after: [place, 2], parameter: -1, rest: -1, scope }
  );
  const all = { pattern: "/a", methods: ["GET"], scope: -1 };
  const app = routed(
    { hosts: [{ name: "api.test", root: 4 }], tree: [root(1, 8), end(0), end(1), end(2), root(3, 9)], routes: [all, all, all] },
    async (_, route, method) => new Response(`${method} ${route}`),
    async (_, scope, inner) => {
      try {
        return await inner();
      } catch (error) {
        return new Response(`${refused(error)} in ${scope}`);
      }
    },
  );
  const urls = ["http://api.test:81/a", "http://a.test/a", "http://api.test/b", "http://api.test/c", "http://a.test/c"];
  const answers = urls.map(async (url) => {
    const request = new Request(url);
    const answer = await app.fetch(request, Ctx.of(request, {}));
    return `${url} ${await answer.text()}`;
  });
  return await Promise.all(answers);
}

export async function run(): Promise<string> {
  const wide: Place = {
    route: -1,
    fixed: ["a", "b", "c", "d", "e"],
    after: [1, 2, 3, 4, 5],
    parameter: -1,
    rest: -1,
    scope: -1,
  };
  const row = [wide, end(0), end(1), end(2), end(3), end(4)];
  return [
    ...PATHS.map((path) => `${path} ${found(path)}`),
    ["a", "b", "c", "d", "e", "", "bb", "f"].map((name) => find(row, [name])?.route ?? "-").join(" "),
    ...["/", "/nothing", "/users/new/2/first", "/users/new/x", "/es/about/us", "/files/", "//about"].map(scoped),
    `${methodFor(["GET"], "HEAD")} ${methodFor(["GET", "HEAD"], "HEAD")} ${methodFor(["POST"], "HEAD")}`,
    `${methodFor(["GET"], "GET")} ${methodFor(["GET"], "get")}`,
    answered(["GET", "POST"], "OPTIONS"),
    answered(["DELETE", "PUT"], "GET"),
    answered(["HEAD"], "PROPFIND"),
    ...await ofHosts(),
  ].join("\n");
}
