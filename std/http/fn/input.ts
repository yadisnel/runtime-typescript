// The input of a server function, checked against its type before the function runs (044 FR-005).
import type { Ctx } from "../../web/context.ts";
import { HttpError } from "../../web/http_error.ts";
import { isValid } from "../../web/native.ts";
import { madeOfTexts, ValidationError } from "../../web/texts.ts";
import { validate } from "../../web/validated.ts";
import { refine } from "../../web/validation_custom.ts";
import { invalid } from "./error.ts";

const BAD_REQUEST = 400;
const UNSUPPORTED = 415;
const INPUT = "i";
const JSON_TYPE = "application/json";
const FORM_TYPES = ["application/x-www-form-urlencoded", "multipart/form-data"];

function checked<I>(make: () => I): I {
  try {
    return make();
  } catch (error) {
    throw error instanceof ValidationError ? invalid(error) : error;
  }
}

function parsed(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch (error) {
    const options = error instanceof Error ? { cause: error } : {};
    throw new HttpError(BAD_REQUEST, "The input is not JSON", options);
  }
}

/** The input that `text` has in JSON; an empty text is `undefined`. */
function inputOf<I>(text: string): I {
  const value = text === "" ? undefined : parsed(text);
  return checked(() => validate<I>(value));
}

/** The input in the URL. */
export function inputOfUrl<I>(ctx: Ctx): I {
  return inputOf<I>(ctx.url.searchParams.get(INPUT) ?? "");
}

/** The type of the body of a request without its parameters. */
function kindOf(ctx: Ctx): string {
  const [kind = ""] = (ctx.headers.get("content-type") ?? "").split(";");
  return kind.trim().toLowerCase();
}

/** The input in a body of JSON. */
export async function inputOfBody<I>(ctx: Ctx): Promise<I> {
  await ctx.whole$();
  const text = await ctx.req.text();
  const kind = kindOf(ctx);
  // A page of another site can send a text of any other type without asking.
  if (kind !== JSON_TYPE && text !== "") {
    throw new HttpError(UNSUPPORTED, `The input is JSON or a form, and not '${kind}'`);
  }
  return inputOf<I>(text);
}

/** Some fields of a form that are not files. */
export class Fields {
  readonly names: readonly string[];
  readonly values: readonly string[];

  constructor(pairs: readonly [string, string][]) {
    this.names = pairs.map(([name]) => name);
    this.values = pairs.map(([, value]) => value);
  }

  get(name: string): string | undefined {
    const at = this.names.indexOf(name);
    return at < 0 ? undefined : this.values[at];
  }

  without(name: string): Fields {
    const pairs: [string, string][] = [];
    for (const [at, value] of this.values.entries()) {
      const own = this.names[at];
      if (own !== undefined && own !== name) {
        pairs.push([own, value]);
      }
    }
    return new Fields(pairs);
  }
}

/** The fields of the body when it is a form. */
export async function fieldsOfBody(ctx: Ctx): Promise<Fields | undefined> {
  if (!FORM_TYPES.includes(kindOf(ctx))) {
    return undefined;
  }
  await ctx.whole$();
  return fieldsOfForm(await ctx.req.formData());
}

export function fieldsOfForm(form: FormData): Fields {
  const pairs: [string, string][] = [];
  for (const [name, value] of form) {
    if (typeof value === "string") {
      pairs.push([name, value]);
    }
  }
  return new Fields(pairs);
}

/** The input that the fields of a form are. */
export function inputOfFields<I>({ names, values }: Fields): I {
  // The form of an action without an input has a button alone.
  if (names.length === 0 && isValid<I>(undefined, refine)) {
    return validate<I>(undefined);
  }
  return checked(() => madeOfTexts<I>(names, values));
}
