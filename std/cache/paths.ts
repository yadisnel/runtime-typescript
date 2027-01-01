// The paths whose pages have to be made again: a core keeps when each one changed, and a request of it takes no
// result from before. The results do not know in which pages they are, as one of them may be in all.
import { TaskLocal } from "../core/task_local.ts";
import type { Ctx } from "../web/context.ts";

export type PathKind = "page" | "layout";

/** The paths that a core remembers. Over them, no request takes a result from before. */
const MOST = 10_000;
/** The same for those of route files, which each request goes through. */
const MOST_ROUTES = 1_000;
const PARAMETER = /^\[[^\].]+\]$/;
const REST = /^\[\.\.\.[^\]]+\]$/;
/** One that the route of its folder has too. */
const OPTIONAL_REST = /^\[\[\.\.\.[^\]]+\]\]$/;

/** The step of each change, by what it is for: a path, or one and those under it. */
const pages = new Map<string, i64>();
const layouts = new Map<string, i64>();
/** The same for the paths of a route file, such as `/blog/[slug]`. */
const routes = new Map<string, { parts: readonly string[]; kind: PathKind; at: i64 }>();
/** The step of the last change of every path; none before the first. */
let all: i64 | undefined;

/** The step before which a result is old for the request that runs. */
const oldBefore = new TaskLocal<i64>();

let steps: i64 = 0;

/** The next step of this core: the order of its changes and of the results that it begins, which a clock may not tell. */
export function step(): i64 {
  steps += 1;
  return steps;
}

function withoutEnd(path: string): string {
  return path.length > 1 && path.endsWith("/") ? path.slice(0, -1) : path;
}

/** `path` as a request has it. */
export function pathOf(path: string): string {
  if (!path.startsWith("/") || path.startsWith("//")) {
    const error = new TypeError(`\`${path}\` is no path: it starts with one \`/\``);
    error.code = "ERR_INVALID_PATH";
    throw error;
  }
  return withoutEnd(new URL(path, "http://localhost").pathname);
}

/** Whether the path with `parts` is one of the route `route`, or is under it when `isTree`. */
function isOf(parts: readonly string[], route: readonly string[], isTree: boolean): boolean {
  for (const [at, wanted] of route.entries()) {
    if (OPTIONAL_REST.test(wanted)) {
      return true;
    }
    const part = parts[at];
    // `/` has an empty part, which is the value of no parameter.
    const hasValue = part !== undefined && part !== "";
    if (REST.test(wanted)) {
      return hasValue;
    }
    if (part !== wanted && !(hasValue && PARAMETER.test(wanted))) {
      return false;
    }
  }
  return isTree || parts.length === route.length;
}

/** Makes what this core has old for the requests of a path from now on. */
export function changePath(path: string, kind: PathKind): void {
  const at = step();
  const parts = path.split("/");
  if (parts.some((part) => [PARAMETER, REST, OPTIONAL_REST].some((kind) => kind.test(part)))) {
    routes.set(`${kind} ${path}`, { parts, kind, at });
  } else {
    (kind === "page" ? pages : layouts).set(path, at);
  }
  if (pages.size + layouts.size > MOST || routes.size > MOST_ROUTES) {
    changePaths();
  }
}

/** The same for every path. */
export function changePaths(): void {
  all = step();
  pages.clear();
  layouts.clear();
  routes.clear();
}

/** The step of the last change that is for `path`; none when nothing changed. */
function lastChange(path: string): i64 | undefined {
  let last = all;
  const note = (at: i64 | undefined): void => {
    if (at !== undefined && (last === undefined || at > last)) {
      last = at;
    }
  };
  if (pages.size + layouts.size + routes.size === 0) {
    return last;
  }
  note(pages.get(path));
  const parts = path.split("/");
  // The layout of `/` is around every page.
  note(layouts.get("/"));
  for (let end: i32 = 2; end <= parts.length; end += 1) {
    note(layouts.get(parts.slice(0, end).join("/")));
  }
  for (const route of routes.values()) {
    if (isOf(parts, route.parts, route.kind === "layout")) {
      note(route.at);
    }
  }
  return last;
}

/** Gives the code that runs the changes of the path of `ctx`, until it calls what this returns. */
export function beginPath(ctx: Ctx): (() => void) | undefined {
  if (all === undefined && pages.size + layouts.size + routes.size === 0) {
    return undefined;
  }
  const last = lastChange(withoutEnd(ctx.url.pathname));
  return last === undefined ? undefined : oldBefore.begin(last);
}

/** `f` for the path of the request that runs, also when it goes on after it. */
export function ofPath<R>(f: () => Promise<R>): () => Promise<R> {
  const last = oldBefore.value;
  return last === undefined ? f : () => oldBefore.run(last, f);
}

/** Whether a result that began at the step `begun` is old for the request that runs. */
export function isBefore(begun: i64): boolean {
  const last = oldBefore.value;
  return last !== undefined && begun < last;
}
