// What the servers that a program starts with `serve` of `rt:http` answer. That module puts its function here, and so does
// the one of the server functions, which these servers answer too.
import type { Ctx } from "./context.ts";

interface Servers {
  /** Answers a request that one of these servers received; `undefined` when it came to the one of `src/main.ts`. */
  answer: ((id: number, ctx: Ctx) => Promise<Response> | undefined) | undefined;
  /** Gives what answers a request to the server functions; `undefined` for any other. */
  functions: ((ctx: Ctx) => (() => Promise<Response>) | undefined) | undefined;
}

export const servers: Servers = { answer: undefined, functions: undefined };
