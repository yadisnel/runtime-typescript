// What a request brings for the input of a server function (044 FR-005).
import type { Ctx } from "../../web/context.ts";
import { HttpError } from "../../web/http_error.ts";

const UNSUPPORTED = 415;
const INPUT = "i";
const JSON_TYPE = "application/json";
const FORM_TYPES = ["application/x-www-form-urlencoded", "multipart/form-data"];

/** The text of the input in the URL; empty when there is none. */
export function textOfUrl(ctx: Ctx): string {
  return ctx.url.searchParams.get(INPUT) ?? "";
}

/** The type of the body of a request without its parameters. */
function kindOf(ctx: Ctx): string {
  const [kind = ""] = (ctx.headers.get("content-type") ?? "").split(";");
  return kind.trim().toLowerCase();
}

/** The text of the input in a body of JSON; empty when there is none. */
export async function textOfBody(ctx: Ctx): Promise<string> {
  await ctx.whole$();
  const text = await ctx.req.text();
  const kind = kindOf(ctx);
  // A page of another site can send a text of any other type without asking.
  if (kind !== JSON_TYPE && text !== "") {
    throw new HttpError(UNSUPPORTED, `The input is JSON or a form, and not '${kind}'`);
  }
  return text;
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
