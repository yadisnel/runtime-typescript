// @http
// The bodies that a client of `rt:http` takes besides a text: those of a `RequestInit`.
import { type HttpClient, httpClient } from "rt:http";
import { NetError } from "rt:net";
import { Duration } from "rt:time";

const SERVER = "http://127.0.0.1:8080";

function streamOf(...parts: string[]): ReadableStream<Uint8Array> {
  const encoder = new TextEncoder();
  return new ReadableStream<Uint8Array>({
    start(controller) {
      for (const part of parts) {
        controller.enqueue(encoder.encode(part));
      }
      controller.close();
    },
  });
}

async function said(asked: Promise<Response>, boundary = ""): Promise<string> {
  try {
    const text = await (await asked).text();
    return boundary === "" ? text : text.replaceAll(boundary, "limit").replaceAll("\r\n", "|");
  } catch (error) {
    return error instanceof NetError ? error.code : String(error);
  }
}

/** The body of an answer comes as the server sends it: the second part waits for a request made after the first one. */
async function inParts(client: HttpClient): Promise<string[]> {
  const decoder = new TextDecoder();
  const lines: string[] = [];
  const reader = (await client.get("/parts")).body?.getReader();
  const first = await reader?.read();
  lines.push(`${decoder.decode(first?.value)} ${client.stats().idle}`);
  await client.post("/go");
  const second = await reader?.read();
  const last = await reader?.read();
  lines.push(`${decoder.decode(second?.value)} ${last?.done} ${client.stats().open} ${client.stats().idle}`);

  const cancelled = await client.get("/parts");
  await cancelled.body?.cancel();
  lines.push(`cancelled: ${client.stats().open} ${cancelled.bodyUsed}`);
  const controller = new AbortController();
  const stopped = await client.get("/parts", { signal: controller.signal });
  controller.abort(new Error("no more"));
  lines.push(`stopped: ${stopped.status} ${await said(Promise.resolve(stopped))} ${client.stats().open}`);
  return lines;
}

export async function run(): Promise<string> {
  const client = httpClient({ allowPrivate: true, proxy: null, baseUrl: SERVER });
  const lines: string[] = [];
  lines.push(await said(client.post("/a", { body: new Blob(["blob"], { type: "image/png" }) })));
  lines.push(await said(client.post("/a", { body: new Uint8Array([104, 105]).buffer })));
  lines.push(await said(client.post("/a", { body: streamOf("in ", "parts") })));
  lines.push(await said(client.post("/to/307?/a", { body: streamOf("again") })));
  lines.push(await said(client.put("/a", { body: new Blob(["x"]), headers: { "content-type": "a/b" } })));

  const form = new FormData();
  form.append("name", "Ana");
  form.append("file", new Blob(["12345"], { type: "text/plain" }), "a.txt");
  const sent = await client.post("/a", { body: form });
  const text = await sent.text();
  const boundary = /boundary=([^ ,;"]+)/.exec(text)?.[1] ?? "none";
  lines.push(text.replaceAll(boundary, "limit").replaceAll("\r\n", "|"));

  const endless = new ReadableStream<Uint8Array>({ pull: () => new Promise<void>(() => {}) });
  lines.push(await said(client.post("/a", { body: endless, timeout: Duration.millis(5) })));
  const stopped = new ReadableStream<Uint8Array>({ pull: () => new Promise<void>(() => {}) });
  const signal = AbortSignal.abort(new Error("no more"));
  lines.push(await said(client.post("/a", { body: stopped, signal })));
  lines.push(await said(client.get("/a", { body: form })));
  await client.close();
  lines.push(...await inParts(client));
  return lines.join("\n");
}
