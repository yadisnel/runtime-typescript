// `auth` (047 FR-006): the user of the session of a request.

import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import { type Middleware, middleware } from "../web/middleware.ts";
import type { SessionManager } from "./session.ts";

const UNAUTHORIZED = 401;

/** What `auth` needs: the sessions, and the function that reads a user. */
export interface AuthOptions<U> {
  readonly session: SessionManager<{ userId: string }>;
  /** The user with an id; null for one that there is not any more. */
  readonly load: (id: string) => Promise<U | null>;
}

/** The step that says who the user is, and what asks for one. */
export interface Auth<U> extends Middleware<object, { user: U | null }> {
  /** The user of the request. Without one, or without this step before, the answer is a 401. */
  require(ctx: Ctx): U;
}

/**
 * A step that loads the user of each request from its session.
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * interface User { id: string; name: string }
 * const users: User[] = [{ id: "1", name: "Ada" }];
 * const signedIn = auth({
 *   session: session<{ userId: string }>({ secret: "a secret with at least 32 characters" }),
 *   load: async (id) => users.find((user) => user.id === id) ?? null,
 * });
 * export function GET(ctx: Ctx): string {
 *   return signedIn.require(ctx).name;
 * }
 * ```
 */
export function auth<U>(options: AuthOptions<U>): Auth<U> {
  const { session, load } = options;
  const users = new WeakMap<Request, { user: U }>();
  const step = middleware<object, { user: U | null }>(async (ctx, next) => {
    const found = await session.read(ctx);
    const user = found === null ? null : await load(found.userId);
    if (user !== null) {
      users.set(ctx.req, { user });
    }
    ctx.set("user", user);
    return await next();
  });
  return {
    ...step,
    require: (ctx) => {
      const known = users.get(ctx.req);
      if (known === undefined) {
        throw new HttpError(UNAUTHORIZED, "Unauthorized");
      }
      return known.user;
    },
  };
}
