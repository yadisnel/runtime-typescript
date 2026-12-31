// @std: trace/span trace/context
// The metrics and the spans of the commands of `rt:redis`. Nobody listens on the port 1, so all of them fail.
// The tests run on one core that says it is two, so `collect` finds the numbers of the core twice.
import { metrics } from "rt:metrics";
import { redis } from "rt:redis";
import { trace } from "rt:trace";
import { Identity } from "rt:trace/context";
import { tracing } from "rt:trace/span";

const lines: string[] = [];
let outer = "";

tracing.isExported = true;
tracing.sampler = "always";
tracing.export = ({ parentId, name, kind, attributes }) => {
  const shown = [...attributes].map(([key, value]) => `${key}=${value}`).join(" ");
  lines.push(`${kind} ${name} child ${new Identity(0, 0, parentId, false, "").shown.spanId === outer} ${shown}`);
};

async function failure(work: () => Promise<unknown>): Promise<void> {
  try {
    await work();
    lines.push("no error");
  } catch {
    lines.push("an error");
  }
}

export async function run(): Promise<string> {
  await using client = redis.connect("redis://127.0.0.1:1");
  await trace.span("outer", async (span) => {
    outer = span.context.spanId;
    await failure(() => client.set("a secret key", "a secret value"));
    await failure(() => client.pipeline().get("a").get("b").exec());
    await failure(() => client.multi().get("a").exec());
    await failure(() => client.script("return 1").run([], []));
    await failure(() => client.command(["get", "a"]));
  });
  const all = (await metrics.collect()).split("\n").filter((line) => line.startsWith("rt_redis_"));
  lines.push(...all.filter((line) => !line.includes("_bucket") && !line.includes("_sum")));
  lines.push(`${all.join().includes("secret")}`);
  return lines.join("\n");
}
