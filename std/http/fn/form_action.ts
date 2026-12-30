// `formAction` (044 FR-013): an action of a form, which gives back what is wrong with its fields together with their values.
import { HashMap } from "../../collections/structures/hashmap.ts";
import type { Ctx } from "../../web/context.ts";
import { validate } from "../../web/validated.ts";
import { answerOf, isOfPage, received } from "./action.ts";
import { FnError } from "./error.ts";
import { type Flash, keepFlash, takeFlash } from "./flash.ts";
import { AnyAction, type AnyQuery, checkMethod, textOf } from "./function.ts";
import { Fields, fieldsOfForm, inputOfBody, inputOfFields } from "./input.ts";
import { back, invalidateAfter, Redirection } from "./redirect.ts";

/** The names of the fields whose values the page does not get back, which `Field` adds for `type="password"`. */
const SECRET_FIELD = "rt-secret";
const PASSWORD = /passw|pwd/i;
const SERVER_ERROR = 500;

export type ActionResult<O> = { ok: true; value: O } | {
    ok: false;
    /** What is wrong with each field. */
    fieldErrors: HashMap<string, string[]>;
    /** What is wrong with the form as a whole. */
    formError?: string | undefined;
    /** What the person wrote, without the passwords and the secrets. */
    values: HashMap<string, string>;
  };

export interface FormActionOptions {
  /** The queries whose outputs are old after the action, or `page` for all those of the page. */
  invalidates?: AnyQuery[] | "page";
  /** The fields whose values never go back to the page, besides the passwords. */
  secrets?: string[];
}

type Run<I, O> = (ctx: Ctx, input: I) => Promise<O>;

/** The result with its maps as lists of pairs, which is how they go through the network. */
interface Refused {
  ok: false;
  fieldErrors: [string, string[]][];
  formError?: string | undefined;
  values: [string, string][];
}

/**
 * A function of the server that receives a form, which also works without JavaScript.
 * @example
 * ```ts
 * const send = formAction(async (_ctx, input: { email: string }) => input.email);
 * async function handler(ctx: Ctx, form: FormData): Promise<string> {
 *   const result = await send.call(ctx, form);
 *   return result.ok ? result.value : "wrong";
 * }
 * ```
 */
export class FormAction<I, O> extends AnyAction {
  readonly kind = "action";
  readonly #run: Run<I, O>;
  readonly #options: FormActionOptions;

  constructor(run: Run<I, O>, options: FormActionOptions) {
    super();
    this.#run = run;
    this.#options = options;
  }

  /** Calls the function in the server, without a request. */
  async call(ctx: Ctx, input: I | FormData): Promise<ActionResult<O>> {
    if (input instanceof FormData) {
      const fields = fieldsOfForm(input);
      return await this.#result(ctx, fields, () => inputOfFields<I>(fields.without(SECRET_FIELD)));
    }
    return await this.#result(ctx, new Fields([]), () => input);
  }

  /** What the action left for the page of `ctx` when a browser without JavaScript sent the form. The next page has nothing. */
  resultOf(ctx: Ctx): ActionResult<O> | undefined {
    const flash = takeFlash(ctx, this.name$);
    if (flash === undefined) {
      return undefined;
    }
    if (flash.ok) {
      const { value } = flash;
      return { ok: true, value: validate<O>(value === undefined ? undefined : JSON.parse(value)) };
    }
    const { fields, formError, values } = flash;
    return { ok: false, fieldErrors: new HashMap(fields), formError, values: new HashMap(values) };
  }

  async answer$(ctx: Ctx): Promise<Response> {
    checkMethod(ctx, ["POST"]);
    // Every one has the protection.
    const fields = await received(ctx, true);
    const isPage = isOfPage(ctx);
    try {
      const result = fields === undefined
        ? await this.#ofBody(ctx)
        : await this.#result(ctx, fields, () => inputOfFields<I>(fields.without(SECRET_FIELD)));
      if (result.ok) {
        invalidateAfter(ctx, this.#options.invalidates, this.invalidates$);
      }
      return isPage ? this.#toPage(ctx, result) : textual(result);
    } catch (error) {
      if (error instanceof Redirection) {
        invalidateAfter(ctx, this.#options.invalidates, this.invalidates$);
        return error.answer(ctx, isPage);
      }
      throw error;
    }
  }

  async #ofBody(ctx: Ctx): Promise<ActionResult<O>> {
    let input: I;
    try {
      input = await inputOfBody<I>(ctx);
    } catch (error) {
      return this.#refused(error, new Fields([]));
    }
    return await this.#result(ctx, new Fields([]), () => input);
  }

  async #result(ctx: Ctx, fields: Fields, input: () => I): Promise<ActionResult<O>> {
    try {
      return { ok: true, value: await this.#run(ctx, input()) };
    } catch (error) {
      return this.#refused(error, fields);
    }
  }

  /** The result of an error that is for who sent the form; any other one is thrown again. */
  #refused(error: unknown, fields: Fields): ActionResult<O> {
    if (!(error instanceof FnError) || !error.expose || error.status >= SERVER_ERROR) {
      throw error;
    }
    const fieldErrors = new HashMap<string, string[]>(error.fields ?? []);
    const whole = fieldErrors.get("");
    fieldErrors.delete("");
    const formError = whole?.join("\n") ?? (error.fields === undefined ? error.message : undefined);
    return { ok: false, fieldErrors, formError, values: this.#shown(fields) };
  }

  /** The values that the page may have again. */
  #shown({ names, values }: Fields): HashMap<string, string> {
    const secrets = new Set<string>([SECRET_FIELD, ...(this.#options.secrets ?? [])]);
    for (const [at, name] of names.entries()) {
      if (name === SECRET_FIELD) {
        secrets.add(values[at] ?? "");
      }
    }
    const shown = new HashMap<string, string>();
    for (const [at, name] of names.entries()) {
      if (!secrets.has(name) && !PASSWORD.test(name)) {
        shown.set(name, values[at] ?? "");
      }
    }
    return shown;
  }

  #toPage(ctx: Ctx, result: ActionResult<O>): Response {
    const name = this.name$;
    const flash: Flash = result.ok
      ? { name, ok: true, value: textOf(result.value), fields: [], values: [] }
      : {
          name,
          ok: false,
          fields: [...result.fieldErrors],
          formError: result.formError,
          values: [...result.values],
        };
    keepFlash(ctx, flash);
    return back(ctx);
  }
}

function textual<O>(result: ActionResult<O>): Response {
  if (result.ok) {
    return answerOf(result);
  }
  const { fieldErrors, formError, values } = result;
  const refused: Refused = {
    ok: false,
    fieldErrors: [...fieldErrors],
    formError,
    values: [...values],
  };
  return answerOf(refused);
}

/**
 * Makes a function of the server that receives a form, whose fields are checked against its type.
 * @example
 * ```ts
 * const signUp = formAction(async (_ctx, input: { email: string }) => {
 *   if (input.email === "") throw new FnError(400, "ERR_NO_EMAIL", "Write your email.");
 *   return input.email;
 * });
 * ```
 */
export function formAction<I, O>(
  f: (ctx: Ctx, input: I) => Promise<O>,
  options: FormActionOptions = {},
): FormAction<I, O> {
  return new FormAction(f, options);
}
