// What the queries, the actions and the streams have in common (044).
import type { Ctx } from "../../web/context.ts";
import { HttpError } from "../../web/http_error.ts";

/** The path of every function, before its name. */
export const PATH = "/_rt/fn";

const NOT_ALLOWED = 405;
const NO_CONTENT = 204;

/**
 * What a function of the server is: it reads, it changes something, or it gives values as it has them.
 * @example
 * ```ts
 * function isRead(kind: FunctionKind): boolean {
 *   return kind === "query";
 * }
 * console.log(isRead("action")); // false
 * ```
 */
export type FunctionKind = "query" | "action" | "stream";

export abstract class ServerFunction {
  abstract readonly kind: FunctionKind;
  /** Its name in the URL, which the program gives it when it starts; empty for one that no `*.server.ts` file exports. */
  name$ = "";

  /** The path that calls it, such as the `action` of a form. */
  get url(): string {
    if (this.name$ === "") {
      const error = new TypeError("Only a function that a '*.server.ts' file exports has a URL");
      error.code = "ERR_FN_PRIVATE";
      throw error;
    }
    return `${PATH}/${this.name$}`;
  }

  /** Answers a request to its URL. */
  abstract answer$(ctx: Ctx): Promise<Response>;
}

/**
 * An action of any types.
 * @example
 * ```ts
 * function count(actions: readonly AnyAction[]): number {
 *   return actions.length;
 * }
 * ```
 */
export abstract class AnyAction extends ServerFunction {
  /** The queries that say that this action invalidates them. */
  readonly invalidates$: AnyQuery[] = [];
}

/**
 * A query of any types.
 * @example
 * ```ts
 * const users = query(async (_ctx, input: { page: i32 }) => [`page ${input.page}`]);
 * const shown: AnyQuery[] = [users];
 * ```
 */
export abstract class AnyQuery extends ServerFunction {
  /** The actions after which its outputs are old. */
  readonly invalidatedBy$: readonly AnyAction[];

  constructor(invalidatedBy: readonly AnyAction[]) {
    super();
    this.invalidatedBy$ = invalidatedBy;
  }
}

/** Refuses a request whose method is not one of `allowed`. */
export function checkMethod(ctx: Ctx, allowed: readonly string[]): void {
  if (!allowed.includes(ctx.method)) {
    const allow = allowed.join(", ");
    throw new HttpError(
      NOT_ALLOWED,
      `The method ${ctx.method} is not one of ${allow}`,
      { headers: [["allow", allow]] },
    );
  }
}

/** The output of a function in JSON; `undefined` when there is none. */
export function textOf<O>(output: O): string | undefined {
  return output === undefined ? undefined : JSON.stringify(output);
}

export function empty(headers: [string, string][] = []): Response {
  return new Response(null, { status: NO_CONTENT, headers });
}
