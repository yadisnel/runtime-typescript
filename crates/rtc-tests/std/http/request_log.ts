// The middleware of the line of each request in the log (033 FR-010). These requests are of no server, so none has a line.
import { Ctx, type Middleware, requestLog } from "rt:http";
import { through } from "rt:web/middleware";

const seen: string[] = [];

function skip(ctx: Ctx): boolean {
  seen.push(ctx.url.pathname);
  return ctx.url.pathname === "/health";
}

async function answered(path: string, steps: Middleware[]): Promise<string> {
  const ctx = Ctx.of(new Request(`https://a.example${path}`), {});
  const answer = await through(ctx, steps, async () => new Response(`of ${path}`, { status: 201 }));
  return `${answer.status} ${await answer.text()} "${ctx.traceId}"`;
}

export async function run(): Promise<string> {
  const out = [
    await answered("/", [requestLog()]),
    await answered("/a", [requestLog({ level: "debug" }), requestLog({ skip })]),
    await answered("/health", [requestLog({ level: "warn", skip })]),
  ];
  return [...out, seen.join()].join("\n");
}
