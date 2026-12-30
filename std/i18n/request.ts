// The locale of a request (049): its cookie, `Accept-Language` or the one of the project.

import type { Ctx } from "../web/context.ts";
import { followLocale } from "../web/validation_messages.ts";
import { rangesOf } from "./negotiate.ts";

const COOKIE = "locale";
const YEAR = 365 * 24 * 60 * 60 * 1000;
/** What may be the tag of a locale: `Intl` throws an error for another text, and a visitor may send any. */
const TAG = /^[A-Za-z]{2,8}(?:-[A-Za-z0-9]{1,8})*$/;

let usual = "";

/** The nearest locale of the project to one of `tags`, or the one of the project when it has none. */
function embedded(tags: readonly string[]): string {
  return new Intl.NumberFormat([...tags]).resolvedOptions().locale;
}

/** Whether the project has `tag`, or one that is nearest to it. */
function isEmbedded(tag: string): boolean {
  return TAG.test(tag) && Intl.NumberFormat.supportedLocalesOf(tag).length > 0;
}

/** The locale of what no request asks for: `i18n.default`. */
export function currentLocale(): string {
  if (usual === "") {
    usual = embedded([]);
  }
  return usual;
}

/**
 * The language of a request: the one it chose, or the first it accepts that the project has.
 * @example
 * ```ts
 * console.log(locale().length > 0); // true
 * ```
 */
export function locale(ctx?: Ctx): string {
  if (ctx === undefined) {
    return currentLocale();
  }
  const chosen = ctx.cookies.get(COOKIE);
  if (chosen !== undefined && isEmbedded(chosen)) {
    return embedded([chosen]);
  }
  const asked = rangesOf(ctx.headers.get("accept-language") ?? "").filter(isEmbedded);
  return asked.length === 0 ? currentLocale() : embedded(asked);
}

/**
 * Keeps in a cookie the language that somebody chose.
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * function useSpanish(ctx: Ctx): void {
 *   setLocale(ctx, "es");
 * }
 * ```
 */
export function setLocale(ctx: Ctx, tag: string): void {
  if (!isEmbedded(tag)) {
    throw new RangeError(`The project has no locale \`${tag}\``);
  }
  ctx.cookies.set(COOKIE, tag, {
    path: "/",
    expires: new Date(Date.now() + YEAR),
    sameSite: "lax",
  });
}

// The messages of the validation are in the active locale (FR-007).
followLocale(currentLocale);
