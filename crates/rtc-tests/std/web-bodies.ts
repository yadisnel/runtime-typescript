// The bodies of `Request` and `Response`, and what a request keeps of its constructor (021 FR-003).
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

async function failure(run: () => Promise<unknown>): Promise<string> {
  try {
    await run();
  } catch (error) {
    if (error instanceof Error) {
      return error.name;
    }
  }
  return "no error";
}

const url = "https://example.com/a";

export async function run(): Promise<string> {
  const request = new Request(url, { method: "post", body: new Uint8Array([104, 105]) });
  out(request.method, request.bodyUsed, request.headers.get("content-type"), request.body !== null);
  const copy = request.clone();
  out(await request.text(), request.bodyUsed, copy.bodyUsed);
  out(await copy.bytes(), await failure(() => copy.text()));
  out(request.cache, request.credentials, request.destination === "", request.integrity === "", request.keepalive);
  out(request.mode, request.redirect, request.referrer, request.referrerPolicy === "", request.signal.aborted);

  const controller = new AbortController();
  const first = new Request(url, {
    method: "PUT",
    body: "text",
    cache: "no-store",
    redirect: "manual",
    signal: controller.signal,
  });
  const second = new Request(first, { headers: { a: "b" } });
  out(first.bodyUsed, second.method, second.cache, second.redirect, second.headers.get("a"), await second.text());
  controller.abort();
  out(first.signal.aborted, second.signal.aborted);

  const response = new Response(new Blob(["{\"a\":1}"], { type: "application/json" }));
  out(response.headers.get("content-type"), JSON.stringify(await response.json()));
  out(new Response().body, await new Response().text() === "", new Response(null).bodyUsed);
  const chunks = new Response(new ReadableStream({
    start: (output) => {
      output.enqueue(new TextEncoder().encode("a\u00f1").slice(0, 2));
      output.enqueue(new Uint8Array([0xb1, 98]));
      output.close();
    },
  }));
  const twin = chunks.clone();
  out(await chunks.text(), chunks.bodyUsed, (await twin.arrayBuffer()).byteLength);
  const held = new Response("held");
  const reader = held.body?.getReader();
  out(held.bodyUsed, await failure(() => held.text()));
  const read = await reader?.read();
  out(held.bodyUsed, read?.done, read?.value);
  const blob = await new Response("b", { headers: { "content-type": "x/y" } }).blob();
  out(blob.type, blob.size);
  return lines.join("\n");
}
