// The URLs of the server functions of a program. The compiler writes the list of them.
// @internal

import { inAction } from "../cache/tags.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import type { Application } from "../web/serve.ts";
import { servers } from "../web/servers.ts";
import { refusal } from "./fn/error.ts";
import { AnyQuery, checkMethod, PATH, type ServerFunction } from "./fn/function.ts";
import { observed } from "./fn/observed.ts";

// What the code that the compiler writes for each function calls.
export { HashMap } from "../collections/structures/hashmap.ts";
export { HashSet } from "../collections/structures/hashset.ts";
export { decimal } from "../num/decimal.ts";
export { madeOfTexts } from "../web/texts.ts";
export {
  type BigText,
  type BytesText,
  type DecimalText,
  held,
  heldLong,
  isList,
  type LongText,
  readBig,
  readBytes,
  readDate,
  readDecimal,
  readLong,
  readNumber,
  readSingle,
  readUnsigned,
  readUrl,
  same,
  type Special,
  textIn,
  type UnsignedText,
  type UrlText,
  wireOf,
  writeBytes,
  writeDate,
  writeDecimal,
  writeNumber,
  writeSingle,
  writeUrl,
  writeLong,
  writeUnsigned,
  writeBig,
  absent,
} from "./fn/wire.ts";

const CONFLICT = 409;

/** A function that a `*.server.ts` file exports. */
export interface Exported {
  /** Its name in the URL. */
  readonly name: string;
  /** Its file and its export, as `src/people.server.ts#list`, for whoever reads the metrics. */
  readonly label: string;
  readonly of: ServerFunction;
}

/** Whether the page of the request reads its answer: an error of the server is then a page too. */
function isOfPage(ctx: Ctx): boolean {
  return ctx.method === "POST" && (ctx.headers.get("accept") ?? "").includes("text/html");
}

/** The answer of `of`, or the error that its client may read, which is no failure of the function. */
async function attempted(of: ServerFunction, ctx: Ctx): Promise<Response | HttpError> {
  try {
    // What an action changes, its client sees in the next answer.
    return of.kind === "action"
      ? await inAction.run(true, () => of.answer$(ctx))
      : await of.answer$(ctx);
  } catch (error) {
    if (error instanceof HttpError && error.expose) {
      return error;
    }
    throw error;
  }
}

class Functions {
  readonly #functions = new Map<string, Exported>();

  constructor(all: readonly Exported[]) {
    for (const exported of all) {
      const { name, of } = exported;
      of.name$ = name;
      this.#functions.set(name, exported);
      if (of instanceof AnyQuery) {
        for (const action of of.invalidatedBy$) {
          action.invalidates$.push(of);
        }
      }
    }
  }

  /** The names of all of them, with which a deployment knows the ones that an executable has. */
  list(ctx: Ctx): Response {
    checkMethod(ctx, ["GET", "HEAD"]);
    return ctx.json({ functions: [...this.#functions.keys()].sort() });
  }

  /** What answers the request of `ctx`, when it is to one of them or to their list. */
  asked(ctx: Ctx): (() => Promise<Response>) | undefined {
    const { pathname } = ctx.url;
    if (pathname === PATH) {
      return async () => this.list(ctx);
    }
    return pathname.startsWith(`${PATH}/`)
      ? () => this.answer(ctx, pathname.slice(PATH.length + 1))
      : undefined;
  }

  async answer(ctx: Ctx, name: string): Promise<Response> {
    const found = this.#functions.get(name);
    if (found === undefined) {
      const headers: [string, string][] = [["x-rt-reload", "1"], ["cache-control", "no-store"]];
      return new Response(null, { status: CONFLICT, headers });
    }
    const { label, of } = found;
    const answer = await observed(label, of.kind, () => attempted(of, ctx));
    if (answer instanceof Response) {
      return answer;
    }
    if (isOfPage(ctx)) {
      throw answer;
    }
    return refusal(answer);
  }
}

/** `app` with the URLs of the functions `all`, inside the middleware of the root of its routes. */
export function withFunctions(all: readonly Exported[], app: Application): Application {
  const functions = new Functions(all);
  servers.functions = (ctx): (() => Promise<Response>) | undefined => functions.asked(ctx);
  return {
    // The functions ask for their bodies once they have said how long one may be.
    takesBodies$: true,
    async fetch(req: Request, ctx: Ctx): Promise<Response> {
      const inner = functions.asked(ctx);
      if (inner === undefined) {
        if (app.takesBodies$ !== true) {
          await ctx.whole$();
        }
        return await app.fetch(req, ctx);
      }
      return app.around === undefined ? await inner() : await app.around(ctx, inner);
    },
  };
}
