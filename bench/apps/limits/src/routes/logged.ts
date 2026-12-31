// The same answer as `plaintext.ts`, with a line in the log.
import type { Ctx } from "rt:http";
import { log } from "rt:log";

export function GET(ctx: Ctx): Response {
  log.info("greeted");
  return ctx.text("Hello, World!");
}
