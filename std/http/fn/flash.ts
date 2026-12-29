// The result of a form that a browser without JavaScript sends (044 FR-014): a sealed cookie that the next page reads once.
import { Sealer } from "../../auth/sealed.ts";
import type { Bytes } from "../../bytes/bytes.ts";
import { get as variable } from "../../config/env.ts";
import { run } from "../../crypto/call.ts";
import { PROCESS_KEY } from "../../crypto/native.ts";
import type { Ctx } from "../../web/context.ts";
import { validate } from "../../web/validated.ts";

const COOKIE = "__Host-rt-flash";
/** What a browser keeps of a cookie: its name and its value. */
const LONGEST = 4096;
/** How many milliseconds a page has to read it. */
const LIFE = 60_000;
/** The secret of the replicas of a program, any of which may make the next page. */
const SECRET = "RT_SECRET";

/** The result of an action of a form. */
export interface Flash {
  /** The name of the action in its URL. */
  name: string;
  ok: boolean;
  /** The output in JSON; none for one that is `undefined`. */
  value?: string | undefined;
  fields: [string, string[]][];
  formError?: string | undefined;
  values: [string, string][];
}

interface Kept {
  until: number;
  flash: Flash;
}

let known: Sealer | undefined;

/** Without a secret of its own, a program has one until it ends, the same for all its cores. */
function sealer(): Sealer {
  if (known === undefined) {
    const secret: string | Bytes = variable(SECRET) ?? run(PROCESS_KEY, [], []);
    known = new Sealer([secret], "flash");
  }
  return known;
}

/** What is left of a result that a cookie does not hold, from the most to the least. */
function shorter(flash: Flash): Flash[] {
  if (flash.ok) {
    return [flash];
  }
  const { name, fields } = flash;
  const formError = flash.formError ?? fields[0]?.[1][0] ?? "";
  return [flash, { ...flash, values: [] }, { name, ok: false, fields: [], formError, values: [] }];
}

/** Leaves `flash` for the next page. An output that is too long is left out whole. */
export function keepFlash(ctx: Ctx, flash: Flash): void {
  const until = Date.now() + LIFE;
  for (const one of shorter(flash)) {
    const kept: Kept = { until, flash: one };
    const sealed = sealer().seal(JSON.stringify(kept));
    if (COOKIE.length + sealed.length <= LONGEST) {
      ctx.cookies.set(COOKIE, sealed);
      return;
    }
  }
}

/** Takes what the action `name` left for the page of `ctx`. */
export function takeFlash(ctx: Ctx, name: string): Flash | undefined {
  const opened = sealer().open(ctx.cookies.get(COOKIE) ?? "");
  if (opened === null) {
    return undefined;
  }
  const { until, flash } = validate<Kept>(JSON.parse(opened.text));
  if (flash.name !== name) {
    return undefined;
  }
  ctx.cookies.delete(COOKIE);
  return until < Date.now() ? undefined : flash;
}
