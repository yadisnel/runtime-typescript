// The span of each request that the server answers.
import { inside } from "rt:core/task_local";
import { trace } from "rt:trace";
import { type EndedSpan, tracing } from "rt:trace/span";
import "rt:trace/server";
import { Identity } from "rt:trace/context";
import { Ctx } from "rt:web/context";
import { Served } from "rt:web/served";
import { traced } from "rt:web/traced";

const PARENT = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
const lines: string[] = [];

function shown(span: EndedSpan): string {
  const { context, kind, name, attributes, events, failure } = span;
  const parentId = span.parentId === 0 ? "" : new Identity(0, 0, span.parentId, false, "").shown.spanId;
  const values = [...attributes].map(([key, value]) => `${key}=${value}`).join(" ");
  const own = context.shown.traceId === PARENT.split("-")[1] ? "its trace" : "a new trace";
  // The id of a span of the program is another one each time.
  const parent = parentId === "" || PARENT.includes(parentId) ? parentId : "a span";
  const end = failure === undefined ? "" : failure === "" ? "failed" : `failed: ${failure}`;
  return `${kind} ${name} [${parent}] ${own} ${events.length} ${end}\n  ${values}`;
}

async function answered(
  url: string,
  headers: [string, string][],
  work: (ctx: Ctx, served: Served) => Promise<void>,
  method: string,
): Promise<void> {
  const request = new Request(url, { headers, method });
  const ctx = Ctx.of(request, {});
  const served = new Served(0);
  const end = traced.begin?.(ctx, served);
  await work(ctx, served);
  end?.();
}

/** The server calls the code of each request from none. */
function answer(
  url: string,
  headers: [string, string][],
  work: (ctx: Ctx, served: Served) => Promise<void>,
  method: string = "GET",
): Promise<void> {
  return inside(0, () => answered(url, headers, work, method));
}

export async function run(): Promise<string> {
  await answer("http://a.example/", [], async () => {
    lines.push(`nobody gets it: ${trace.current() === undefined}`);
  });
  // The trace of whoever asks goes on in what the program asks of others, as it came.
  await answer("http://a.example/", [["traceparent", PARENT], ["tracestate", "a=1"]], async () => {
    await trace.span("inside", async () => {
      const headers = new Headers();
      trace.inject(headers);
      lines.push(`goes on: ${headers.get("traceparent") === PARENT} ${headers.get("tracestate")}`);
    });
  });
  tracing.isExported = true;
  tracing.export = (span) => {
    lines.push(shown(span));
  };
  await answer(
    "http://a.example:8080/users/7?key=secret",
    [["traceparent", PARENT]],
    async (ctx, served) => {
      ctx.route$("/users/:id", ["7"]);
      served.status = 200;
      await trace.span("inside", async () => {});
    },
  );
  await answer("https://a.example/none", [], async (_ctx, served) => {
    served.status = 404;
  });
  await answer("https://a.example/", [], async (_ctx, served) => {
    served.status = 500;
    served.failure = new TypeError("broken");
  });
  await answer("https://a.example/", [], async (_ctx, served) => {
    served.status = 502;
  });
  // A client can write any method, and none of them makes the name of another span.
  await answer("https://a.example/users/7", [], async (ctx, served) => {
    ctx.route$("/users/:id", ["7"]);
    served.status = 405;
  }, "PURGE");
  lines.push(`outside: ${trace.current() === undefined}`);
  return lines.join("\n");
}
