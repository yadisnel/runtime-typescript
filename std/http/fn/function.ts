// What the queries, the actions and the streams have in common (044).
import type { HashMap } from "../../collections/structures/hashmap.ts";
import type { Ctx } from "../../web/context.ts";
import { HttpError } from "../../web/http_error.ts";

/** The path of every function, before its name. */
export const PATH = "/_rt/fn";

/** The names of the fields whose values the page does not get back, which `Field` adds for `type="password"`. */
export const SECRET_FIELD = "rt-secret";
/** The `id` of the form that was sent, for a page with several of the same action. */
export const FORM_FIELD = "rt-form";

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

/** What was wrong with a form. */
export interface FormFailure {
  /** What is wrong with each field. */
  readonly fieldErrors: HashMap<string, string[]>;
  /** What is wrong with the form as a whole. */
  readonly formError?: string | undefined;
  /** What the person wrote, without the passwords and the secrets. */
  readonly values: HashMap<string, string>;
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
  /** Whether a request needs the CSRF token. */
  readonly isProtected$: boolean;

  constructor(isProtected: boolean) {
    super();
    this.isProtected$ = isProtected;
  }

  /** Whether it leaves its result for the page, as one of `formAction` does. */
  get hasResult$(): boolean {
    return false;
  }

  /** Takes what was wrong with the form with this `id` that brought to the page of `ctx`. */
  failureOf$(_ctx: Ctx, _id: string | undefined): FormFailure | undefined {
    return undefined;
  }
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

export function empty(headers: [string, string][] = []): Response {
  return new Response(null, { status: NO_CONTENT, headers });
}
