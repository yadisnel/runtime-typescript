// What the module of the application calls, which `rt test` writes for a project whose tests use `testServer`
//. `crates/rtc-resolve/src/hosted.rs` has the text of that module.
// @internal

import { elementAt } from "../lang/native.ts";
import type { Place } from "../web/router.ts";
import type { Application } from "../web/serve.ts";
import { serverError } from "./errors.ts";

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
