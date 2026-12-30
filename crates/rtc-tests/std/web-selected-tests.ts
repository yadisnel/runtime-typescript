// @environment
// What the Web Platform Tests that rt selects found: each function is the reduction of one of them.

const lines: string[] = [];

function kind(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof Error ? error.name : "another";
  }
}

async function ends(name: string, promise: Promise<unknown>): Promise<string> {
  try {
    await promise;
    return `${name}: right`;
  } catch (error) {
    return `${name}: ${error instanceof Error ? `${error.name} ${error.message}` : "another"}`;
  }
}

async function kindOf(name: string, promise: Promise<unknown>): Promise<void> {
  try {
    await promise;
    lines.push(`${name}: right`);
  } catch (error) {
    lines.push(`${name}: ${error instanceof Error ? error.name : "another"}`);
  }
}

/** The headers of an answer that the platform makes do not change; a copy of them does. */
function fixedHeaders(): void {
  for (const response of [Response.error(), Response.redirect("http://example.com/a"), Response.error().clone()]) {
    const { headers } = response;
    const kinds = [
      kind(() => headers.append("a", "b")),
      kind(() => {
        headers.set("a", "b");
      }),
      kind(() => headers.delete("a")),
    ];
    const copy = new Headers(headers);
    copy.set("a", "b");
    lines.push(`${kinds.join()} ${copy.get("a") ?? "none"} ${headers.get("a") ?? "none"}`);
  }
  new Response("a").headers.set("a", "b");
}

/** `min` is a whole number from 1 to the elements of the view. */
async function leastBytes(): Promise<void> {
  for (const min of [0, -1, 0.5, NaN, 2]) {
    let asked = 0;
    const stream = new ReadableStream({
      type: "bytes",
      pull() {
        asked += 1;
      },
    });
    const reader = stream.getReader({ mode: "byob" });
    await kindOf(`min ${min}`, reader.read(new Uint8Array(1), { min }));
    lines.push(`pulls ${asked}`);
  }
}

/** Only the letters of ASCII are the same in capitals and small. */
async function algorithms(): Promise<void> {
  const usages: KeyUsage[] = ["wrapKey", "unwrapKey"];
  await kindOf("aes-kw", crypto.subtle.generateKey({ name: "aes-kw", length: 128 }, true, usages));
  await kindOf("AES-\u212aW", crypto.subtle.generateKey({ name: "AES-\u212aW", length: 128 }, true, usages));
}

/** The writable end is told to abort before it starts, and then the readable one is cancelled. */
async function abortThenCancel(): Promise<void> {
  const { readable, writable } = new TransformStream();
  const writer = writable.getWriter();
  const abort = writer.abort(new Error("the abort"));
  const cancel = readable.cancel(new Error("the cancel"));
  lines.push(...await Promise.all([ends("abort", abort), ends("cancel", cancel), ends("closed", writer.closed)]));
}

export async function run(): Promise<string> {
  fixedHeaders();
  await leastBytes();
  await algorithms();
  await abortThenCancel();
  lines.push(String(performance.mark("a")), String(performance.measure("b")));
  return lines.join("\n");
}
