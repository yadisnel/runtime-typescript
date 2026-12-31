// `formAction`: an action of a form, which gives back what is wrong with its fields together with their values.
import { HashMap } from "../../collections/structures/hashmap.ts";
import type { Ctx } from "../../web/context.ts";
import { answerOf, isOfPage, received } from "./action.ts";
import { FnError } from "./error.ts";
import { type Flash, keepFlash, seenFlash, takeFlash } from "./flash.ts";
import { tellLeft } from "./flash_cookie.ts";
import {
  AnyAction,
  type AnyQuery,
  checkMethod,
  FORM_FIELD,
  type FormFailure,
  SECRET_FIELD,
} from "./function.ts";
import { Fields, fieldsOfForm, textOfBody } from "./input.ts";
import { back, invalidateAfter, Redirection } from "./redirect.ts";
import { Wire } from "./wire.ts";

const PASSWORD = /passw|pwd/i;
const SERVER_ERROR = 500;

/** What a form action gives to its page: its value, or what is wrong with each field. */
export type ActionResult<O> = { ok: true; value: O } | {
  ok: false;
  /** What is wrong with each field. */
  fieldErrors: HashMap<string, string[]>;
  /** What is wrong with the form as a whole. */
  formError?: string | undefined;
  /** What the person wrote, without the passwords and the secrets. */
  values: HashMap<string, string>;
};

/** What is old after a form action, and the fields that never go back to the page. */
export interface FormActionOptions {
  /** The queries whose outputs are old after the action, or `page` for all those of the page. */
  invalidates?: AnyQuery[] | "page";
  /** The fields whose values never go back to the page, besides the passwords. */
  secrets?: string[];
}

type Run<I, O> = (ctx: Ctx, input: I) => Promise<O>;

/** The parts of a result as they are kept and sent. */
type Parts = Pick<Flash, "ok" | "value" | "fields" | "formError" | "values">;

/** The result as the browser reads it. */
function textOf({ ok, value, fields, formError, values }: Parts): string {
  if (ok) {
    return value === undefined ? `{"ok":true}` : `{"ok":true,"value":${value}}`;
  }
  const refused: Refused = { ok: false, fieldErrors: fields, formError, values };
  return JSON.stringify(refused);
}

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
  readonly wire$ = new Wire<I, O>();
  readonly #run: Run<I, O>;
  readonly #options: FormActionOptions;

  constructor(run: Run<I, O>, options: FormActionOptions) {
    super(true);
    this.#run = run;
    this.#options = options;
  }

  /** Calls the function in the server, without a request. */
  async call(ctx: Ctx, input: I | FormData): Promise<ActionResult<O>> {
    if (input instanceof FormData) {
      const fields = fieldsOfForm(input);
      return await this.#ofFields(ctx, fields);
    }
    return await this.#result(ctx, new Fields([]), () => input);
  }

  /** What the action left for the page of `ctx` when a browser without JavaScript sent the form. The next page has nothing. */
  resultOf(ctx: Ctx): ActionResult<O> | undefined {
    const flash = takeFlash(ctx, this.name$);
    return flash === undefined ? undefined : this.#resultIn(flash);
  }

  /** What `resultOf` gives, which stays there for the form, and which the code of the islands finds in the page. */
  left$(ctx: Ctx): { readonly value: ActionResult<O> } | undefined {
    const flash = seenFlash(ctx, this.name$);
    if (flash === undefined) {
      return undefined;
    }
    tellLeft(ctx, flash.name, flash.form, textOf(flash));
    return { value: this.#resultIn(flash) };
  }

  #resultIn(flash: Flash): ActionResult<O> {
    if (flash.ok) {
      const { value } = flash;
      return { ok: true, value: this.wire$.outputOf(value ?? "") };
    }
    const { fields, formError, values } = flash;
    return { ok: false, fieldErrors: new HashMap(fields), formError, values: new HashMap(values) };
  }

  override get hasResult$(): boolean {
    return true;
  }

  override failureOf$(ctx: Ctx, id: string | undefined): FormFailure | undefined {
    const flash = seenFlash(ctx, this.name$);
    // The code of the islands gives it too to every form that has the same `id`, or none.
    if (flash === undefined || flash.ok || flash.form !== id) {
      return undefined;
    }
    tellLeft(ctx, flash.name, flash.form, textOf(flash));
    const { fields, formError, values } = flash;
    return { fieldErrors: new HashMap(fields), formError, values: new HashMap(values) };
  }

  async answer$(ctx: Ctx): Promise<Response> {
    checkMethod(ctx, ["POST"]);
    const fields = await received(ctx, this.isProtected$);
    const isPage = isOfPage(ctx);
    try {
      const result = fields === undefined
        ? await this.#ofBody(ctx)
        : await this.#ofFields(ctx, fields);
      if (result.ok) {
        invalidateAfter(ctx, this.#options.invalidates, this.invalidates$);
      }
      const parts = this.#partsOf(result);
      if (!isPage) {
        return answerOf(textOf(parts));
      }
      keepFlash(ctx, { name: this.name$, form: fields?.get(FORM_FIELD), ...parts });
      return back(ctx);
    } catch (error) {
      if (error instanceof Redirection) {
        invalidateAfter(ctx, this.#options.invalidates, this.invalidates$);
        return error.answer(ctx, isPage);
      }
      throw error;
    }
  }

  async #ofFields(ctx: Ctx, fields: Fields): Promise<ActionResult<O>> {
    const own = fields.without(SECRET_FIELD).without(FORM_FIELD);
    return await this.#result(ctx, fields, () => this.wire$.inputOfFields(own));
  }

  async #ofBody(ctx: Ctx): Promise<ActionResult<O>> {
    let input: I;
    try {
      input = this.wire$.input(await textOfBody(ctx));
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
    const secrets = new Set<string>([SECRET_FIELD, FORM_FIELD, ...(this.#options.secrets ?? [])]);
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

  #partsOf(result: ActionResult<O>): Parts {
    if (result.ok) {
      return { ok: true, value: this.wire$.output(result.value), fields: [], values: [] };
    }
    const { fieldErrors, formError, values } = result;
    return { ok: false, fields: [...fieldErrors], formError, values: [...values] };
  }
}

/**
 * Makes a function of the server that receives a form, whose fields are checked against its type.
 * @example
 * ```ts
 * const signUp = formAction(async (_ctx, input: { email: string }) => {
 *   if (input.email === "") throw new FnError(400, "NO_EMAIL", "Write your email.");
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
