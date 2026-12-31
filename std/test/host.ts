// Where the application of a project comes to its tests. In a program with server functions, the module that the compiler
// writes for them is between this one and what `rt test` writes, and gives them too: `crates/rtc-types/src/functions.rs`.
// @internal

import { type Exported, withFunctions } from "../http/functions.ts";
import { startHooks, stopHooks } from "../http/lifecycle.ts";
import type { Ctx } from "../web/context.ts";
import type { Application } from "../web/serve.ts";
import { serverError } from "./errors.ts";
import { hosted } from "./server.ts";

/** Makes the application with the routes whose files are in `folder`. */
export type Open = (folder: string) => Application;

/** Gives `testServer` the application that `open` makes, with the server functions `all`. */
export function host(open: Open, all: readonly Exported[] = []): void {
  let current: Application | undefined;
  const now = (): Application => {
    if (current === undefined) {
      throw serverError("the server of the test is not open");
    }
    return current;
  };
  // The functions get their names once, and each server has its own routes.
  const application = withFunctions(all, {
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
    stop: (over) => stopHooks(0, over),
  };
}
