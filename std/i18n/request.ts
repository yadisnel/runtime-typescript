// The locale of a request: that of its path, its cookie, `Accept-Language` or the one of the project.

import { programSetting } from "../log/native.ts";
import type { Ctx } from "../web/context.ts";
import { followLocale } from "../web/validation_messages.ts";
import { rangesOf } from "./negotiate.ts";

const COOKIE = "locale";
const YEAR = 365 * 24 * 60 * 60 * 1000;

/** Whether the paths of the project start with their locale. */
const HAS_PREFIX = programSetting("i18n.routing") === "prefix";

let usual = "";

/** What a tag asks for beside its language, as the digits of `es-u-nu-arab`. */
const EXTENSION = /-u-.*$/;

/** The nearest locale of the project to `tag`, or the one of the project when it has none. */
function embedded(tag?: string): string {
  return new Intl.NumberFormat(tag).resolvedOptions().locale.replace(EXTENSION, "");
}

/** Whether the project has `tag`, or one that is nearest to it. A visitor may send any text, which may be no tag. */
function isEmbedded(tag: string): boolean {
  try {
    return Intl.NumberFormat.supportedLocalesOf(tag).length > 0;
  } catch (error) {
    if (error instanceof RangeError) {
      return false;
    }
    throw error;
  }
}

/** The locale of what no request asks for: `i18n.default`. */
export function currentLocale(): string {
  if (usual === "") {
    usual = embedded();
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
  if (HAS_PREFIX) {
    const [, first = ""] = ctx.url.pathname.split("/", 2);
    // A segment as `es-offers` is a tag too, and no locale of the project.
    const found = isEmbedded(first) ? embedded(first) : "";
    if (first !== "" && found.toLowerCase() === first.toLowerCase()) {
      return found;
    }
  }
  const chosen = ctx.cookies.get(COOKIE);
  if (chosen !== undefined && isEmbedded(chosen)) {
    return embedded(chosen);
  }
  const asked = rangesOf(ctx.headers.get("accept-language") ?? "").find(isEmbedded);
  return asked === undefined ? currentLocale() : embedded(asked);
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

// The messages of the validation are in the active locale.
followLocale(currentLocale);
