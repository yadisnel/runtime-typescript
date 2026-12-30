// What the module of the application calls, which `rt test` writes for a project whose tests use `testServer`
// (055 FR-005). `crates/rtc-resolve/src/hosted.rs` has the text of that module.
// @internal

import { ServerFunction } from "../http/fn/function.ts";
import { type Exported, withFunctions } from "../http/functions.ts";
import { startHooks, stopHooks } from "../http/lifecycle.ts";
import { elementAt } from "../lang/native.ts";
import type { Ctx } from "../web/context.ts";
import type { Place } from "../web/router.ts";
import type { Application } from "../web/serve.ts";
import { serverError } from "./errors.ts";
import { hosted } from "./server.ts";

export type { Ctx } from "../web/context.ts";
export { through } from "../web/middleware.ts";
export {
  called,
  guarded,
  type Host,
  type Place,
  type Refusals,
  type Route,
  routed,
} from "../web/router.ts";

const NONE = -1;
/** The folder of all the routes. */
const ROUTES = "src/routes";

/** What a `*.server.ts` file exports and a call gave: a server function, or any other value. */
export interface Candidate {
  readonly name: string;
  readonly label: string;
  readonly of: unknown;
}

/** The places of `tree` with only the routes whose files, which are `files` by their number, are in `folder`. */
export function served(
  tree: readonly Place[],
  files: readonly string[],
  folder: string,
): readonly Place[] {
  if (folder === ROUTES) {
    return tree;
  }
  const isIn = files.map((file) => file.startsWith(`${folder}/`));
  if (!isIn.includes(true)) {
    throw serverError(`no route file is in the folder ${JSON.stringify(folder)}`);
  }
  const kept = (route: number): number => route !== NONE && elementAt(isIn, route) ? route : NONE;
  return tree.map((place) => ({ ...place, route: kept(place.route), rest: kept(place.rest) }));
}

/** The application of `src/main.ts`, which has no route files. */
export function whole(application: Application, folder: string): Application {
  if (folder !== ROUTES) {
    throw serverError("the application of src/main.ts has no route files to choose from");
  }
  return application;
}

function functionsOf(candidates: readonly Candidate[]): Exported[] {
  const found: Exported[] = [];
  for (const { name, label, of } of candidates) {
    if (of instanceof ServerFunction) {
      found.push({ name, label, of });
    }
  }
  return found;
}

/** Gives `testServer` the application that `open` makes, with the server functions among `candidates`. */
export function host(
  open: (folder: string) => Application,
  candidates: readonly Candidate[],
): void {
  let current: Application | undefined;
  const now = (): Application => {
    if (current === undefined) {
      throw serverError("the server of the test is not open");
    }
    return current;
  };
  // The functions get their names once, and each server has its own routes.
  const application = withFunctions(functionsOf(candidates), {
    async fetch(req: Request, ctx: Ctx): Promise<Response> {
      return await now().fetch(req, ctx);
    },
    async around(ctx: Ctx, inner: () => Promise<Response>): Promise<Response> {
      const { around } = now();
      return around === undefined ? await inner() : await around(ctx, inner);
    },
  });
  hosted.application = {
    open(folder: string): Application {
      current = open(folder);
      return application;
    },
    start: () => startHooks(0),
    stop: () => stopHooks(0),
  };
}
