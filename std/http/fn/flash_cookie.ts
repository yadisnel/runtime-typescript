// The cookie with the result of a form, apart from what reads it, which only the programs with forms need.
import type { Ctx } from "../../web/context.ts";

export const FLASH_COOKIE = "__Host-rt-flash";

/**
 * Leaves the result for the code of the islands, which reads it in the page. Each form and each state of this page has it, and
 * the next page does not.
 */
export function tellLeft(ctx: Ctx, name: string, form: string | undefined, result: string): void {
  forgetFlash(ctx);
  ctx.left$ = JSON.stringify([name, form ?? null, result]);
}

/** Has the browser forget the result with the headers of the answer; a part of the page that goes later can still read it. */
export function forgetFlash(ctx: Ctx): void {
  if (ctx.cookies.get(FLASH_COOKIE) !== undefined) {
    ctx.cookies.forget$(FLASH_COOKIE);
  }
}
