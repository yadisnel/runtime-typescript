// The cookie with the result of a form (044 FR-014), apart from what reads it, which only the programs with forms need.
import type { Ctx } from "../../web/context.ts";

export const FLASH_COOKIE = "__Host-rt-flash";

/** Has the browser forget the result with the headers of the answer; a part of the page that goes later can still read it. */
export function forgetFlash(ctx: Ctx): void {
  if (ctx.cookies.get(FLASH_COOKIE) !== undefined) {
    ctx.cookies.forget$(FLASH_COOKIE);
  }
}
