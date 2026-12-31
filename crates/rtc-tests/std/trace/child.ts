// @std: trace/child
// @std: trace/span
// @std: nats/observed
// The spans of the clients of the library: which error ended one, and what a message of NATS is.
import { observed } from "rt:nats/observed";
import { trace } from "rt:trace";
import { inChild } from "rt:trace/child";
import { tracing } from "rt:trace/span";

const lines: string[] = [];

tracing.isExported = true;
tracing.sampler = "always";
tracing.export = ({ name, kind, attributes, failure }) => {
  const shown = [...attributes].map(([key, value]) => `${key}=${value}`).sort();
  lines.push(
    `${kind} ${name} ${shown.join(" ")}${failure === undefined ? "" : ` failed: ${failure}`}`,
  );
};

function cut(): Error {
  const error = new Error("the server left");
  error.code = "ECONNRESET";
  return error;
}

export async function run(): Promise<string> {
  await trace.span("outer", async () => {
    const failing = [
      inChild("GET", "client", [], () => Promise.reject(cut())),
      inChild("GET", "client", [], () => Promise.reject(new TypeError("no"))),
    ];
    for (const { status } of await Promise.allSettled(failing)) {
      lines.push(status);
    }
    await observed("store", "orders", async () => {});
    await observed("request", "orders", async () => {});
  });
  return lines.join("\n");
}
