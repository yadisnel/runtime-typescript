// The result of a form that a browser without JavaScript sends (044 FR-014): a sealed cookie that the next page reads once.
import { programSealer } from "../../auth/program_sealer.ts";
import type { Ctx } from "../../web/context.ts";
import { validate } from "../../web/validated.ts";
import { FLASH_COOKIE } from "./flash_cookie.ts";

/** What a browser keeps of a cookie: its name and its value. */
const LONGEST = 4096;
/** How many milliseconds a page has to read it. */
const LIFE = 60_000;

/** The result of an action of a form. */
export interface Flash {
  /** The name of the action in its URL. */
  name: string;
  /** The `id` of the form. */
  form?: string | undefined;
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

const sealer = programSealer("flash");

/** What is left of a result that a cookie does not hold, from the most to the least. */
function shorter(flash: Flash): Flash[] {
  if (flash.ok) {
    return [flash];
  }
  const { name, form, fields } = flash;
  const formError = flash.formError ?? fields[0]?.[1][0] ?? "";
  return [
    flash,
    { ...flash, values: [] },
    { name, form, ok: false, fields: [], formError, values: [] },
  ];
}

/** Leaves `flash` for the next page. An output that is too long is left out whole. */
export function keepFlash(ctx: Ctx, flash: Flash): void {
  const until = Date.now() + LIFE;
  for (const one of shorter(flash)) {
    const kept: Kept = { until, flash: one };
    const sealed = sealer().seal(JSON.stringify(kept));
    if (FLASH_COOKIE.length + sealed.length <= LONGEST) {
      ctx.cookies.set(FLASH_COOKIE, sealed);
      return;
    }
  }
}

/** Takes what the action `name` left for the page of `ctx`, when it is one that `isWanted`. */
export function takeFlash(
  ctx: Ctx,
  name: string,
  isWanted: (flash: Flash) => boolean = () => true,
): Flash | undefined {
  const opened = sealer().open(ctx.cookies.get(FLASH_COOKIE) ?? "");
  if (opened === null) {
    return undefined;
  }
  const { until, flash } = validate<Kept>(JSON.parse(opened.text));
  if (flash.name !== name || !isWanted(flash)) {
    return undefined;
  }
  ctx.cookies.delete(FLASH_COOKIE);
  return until < Date.now() ? undefined : flash;
}
