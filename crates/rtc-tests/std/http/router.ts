// The router of `src/routes/`: the route of a path in a tree, and the answers of a route without a handler (033 FR-005,
// FR-006). The routes and most of the paths are those of `crates/rtc-resolve/tests/route_tree.rs`.
import { HttpError } from "rt:http";
import { find, methodFor, type Place, withoutHandler } from "rt:web/router";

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
  return { route, fixed: [], after: [], parameter: -1, rest: -1 };
}

const TREE: Place[] = [
  { route: 0, fixed: ["files", "users"], after: [6, 1], parameter: 7, rest: -1 },
  { route: 1, fixed: ["new"], after: [2], parameter: 3, rest: 5 },
  { route: 2, fixed: [], after: [], parameter: 4, rest: -1 },
  { route: 3, fixed: ["edit"], after: [5], parameter: -1, rest: -1 },
  { route: -1, fixed: ["last"], after: [9], parameter: -1, rest: -1 },
  end(4),
  { route: -1, fixed: [], after: [], parameter: -1, rest: 6 },
  { route: -1, fixed: ["about"], after: [8], parameter: -1, rest: -1 },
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
    const route = find(TREE, path);
    return route === undefined ? "none" : `${ROUTES[route.route]} ${JSON.stringify(route.values)}`;
  } catch (error) {
    return refused(error);
  }
}

function answered(exported: string[], method: string): string {
  try {
    const answer = withoutHandler(exported, method);
    return `${answer.status} ${answer.headers.get("allow")}`;
  } catch (error) {
    return refused(error);
  }
}

export function run(): string {
  const wide: Place = {
    route: -1,
    fixed: ["a", "b", "c", "d", "e"],
    after: [1, 2, 3, 4, 5],
    parameter: -1,
    rest: -1,
  };
  const row = [wide, end(0), end(1), end(2), end(3), end(4)];
  return [
    ...PATHS.map((path) => `${path} ${found(path)}`),
    ["a", "b", "c", "d", "e", "", "bb", "f"].map((name) => find(row, `/${name}`)?.route ?? "-").join(" "),
    `${methodFor(["GET"], "HEAD")} ${methodFor(["GET", "HEAD"], "HEAD")} ${methodFor(["POST"], "HEAD")}`,
    `${methodFor(["GET"], "GET")} ${methodFor(["GET"], "get")}`,
    answered(["GET", "POST"], "OPTIONS"),
    answered(["DELETE", "PUT"], "GET"),
    answered(["HEAD"], "PROPFIND"),
  ].join("\n");
}
