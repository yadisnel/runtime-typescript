// The metrics and the spans of the requests to the server functions (044 FR-011).
// @filename: a.server.ts
import { action, type Ctx, FnError, query } from "rt:http";

export const double = query((_: Ctx, value: i32) => value * 2);
export const refuse = action((_: Ctx): void => {
  throw new FnError(409, "ERR_TAKEN", "It is taken");
}, { csrf: false });
export const fail = action((_: Ctx): void => {
  throw new TypeError("broken");
}, { csrf: false });

// @filename: main.ts
import { Ctx } from "rt:http";
import { withFunctions } from "rt:http/functions";
import { metrics } from "rt:metrics";
import { trace } from "rt:trace";
import { type EndedSpan, tracing } from "rt:trace/span";
import { double, fail, refuse } from "./a.server.ts";

const lines: string[] = [];

const app = withFunctions([
  { name: "aaa", label: "src/a.server.ts#double", of: double },
  { name: "bbb", label: "src/a.server.ts#refuse", of: refuse },
  { name: "ccc", label: "src/b.server.ts#fail", of: fail },
], { fetch: () => new Response("page") });

// The compiler writes the code of the inputs and the outputs for an application.
export default app;

async function asked(path: string, init: RequestInit = {}): Promise<void> {
  const ctx = Ctx.of(new Request(`https://a.example${path}`, init), {});
  try {
    lines.push(`${path} ${(await app.fetch(ctx.req, ctx)).status}`);
  } catch (error) {
    lines.push(`${path} ${error instanceof Error ? error.message : "another"}`);
  }
}

function shown({ kind, name, attributes, failure }: EndedSpan): string {
  const values = [...attributes].map(([key, value]) => `${key}=${value}`).join(" ");
  return `  ${kind} ${name} ${failure ?? "-"} ${values}`;
}

export async function run(): Promise<string> {
  const page: RequestInit = { method: "POST", headers: [["accept", "text/html"]] };
  await asked("/_rt/fn/aaa?i=2");
  tracing.isExported = true;
  tracing.export = (span) => {
    lines.push(shown(span));
  };
  await trace.span("request", async () => {
    await asked("/_rt/fn/aaa?i=4");
    // What the client may read is no failure of the function.
    await asked("/_rt/fn/aaa?i=x");
    await asked("/_rt/fn/bbb", { method: "POST" });
    await asked("/_rt/fn/bbb", page);
    await asked("/_rt/fn/ccc", { method: "POST" });
    await asked("/_rt/fn/ddd");
    await asked("/");
  });
  const numbers = (await metrics.collect()).split("\n");
  lines.push(...numbers.filter((line) => /^rt_fn_(calls_total|duration_seconds_count)/.test(line)));
  return lines.join("\n");
}
