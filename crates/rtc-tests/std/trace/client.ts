// @http
// @std: trace/span trace/context
// The span and the headers of the requests of `httpClient`. The server gives back what
// it got.
import { httpClient } from "rt:http";
import { trace } from "rt:trace";
import { Identity } from "rt:trace/context";
import { tracing } from "rt:trace/span";

const lines: string[] = [];
const PARENT = /traceparent: 00-([0-9a-f]{32})-([0-9a-f]{16})-0[01]/;

tracing.isExported = true;
tracing.sampler = "always";
tracing.export = ({ context, parentId, name, kind, attributes, failure }) => {
  const shown = [...attributes]
    .filter(([key]) => key !== "server.port")
    .map(([key, value]) => `${key}=${value}`);
  const isChild = new Identity(0, 0, parentId, false, "").shown.spanId === outer && context.shown.traceId === whole;
  sent.push(context.shown.spanId);
  lines.push(`${kind} ${name} child ${isChild} ${shown.join(" ").replace(/:\d+\//, "/")}${failure === undefined ? "" : " failed"}`);
};

let outer = "";
let whole = "";
const sent: string[] = [];

export async function run(): Promise<string> {
  const client = httpClient({ allowPrivate: true, proxy: null, baseUrl: "http://127.0.0.1:8080" });
  const alone = await (await client.get("/alone")).text();
  lines.push(`outside a span: ${alone.includes("traceparent")} ${sent.length}`);
  await trace.span("outer", async (span) => {
    outer = span.context.spanId;
    whole = span.context.traceId;
    const given = { traceparent: "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01" };
    const text = await (await client.get("/a?secret=1", { headers: given })).text();
    const [, traceId, spanId] = PARENT.exec(text) ?? [];
    lines.push(`the header is of the request: ${traceId === whole} ${spanId === sent.at(-1)}`);
    await client.get("/status/404");
    await client.request("PURGE", "/a");
  });
  await client.close();
  return lines.join("\n");
}
