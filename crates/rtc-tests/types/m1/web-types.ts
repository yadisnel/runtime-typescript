// The declarations of the web standards.
const url = new URL("/orders?page=2", "https://example.com");
export const page: string = url.searchParams.get("page");
for (const [name, value] of url.searchParams) {
  const wrong: number = name + value;
}

const headers = new Headers({ accept: "text/plain" });
headers.append("accept", 1);
export const pairs: [string, string][] = [...headers];

const request = new Request(url, { method: "POST", body: "{}", headers });
request.method = "GET";
export const verb: number = request.method;

export async function read(input: Request): Promise<number> {
  const answer = await fetch(input, { signal: AbortSignal.timeout(1000) });
  if (!answer.ok) {
    return answer.statusText;
  }
  const bytes: string = await answer.bytes();
  for await (const chunk of answer.body ?? []) {
    const first: string = chunk[0] ?? 0;
  }
  return answer.headers.get("content-length");
}

export const made = [
  new Response("ok", { status: 201 }),
  new Response("ok", { status: "201" }),
  Response.redirect(url, 303),
  Response.json({ a: 1 }),
];

const controller = new AbortController();
controller.signal.addEventListener("abort", () => controller.abort());
controller.signal.onabort = (event) => {
  const type: number = event.type;
};
export const aborted: string = controller.signal.aborted;

const target = new EventTarget();
target.dispatchEvent(new CustomEvent("sent", { detail: { id: 1 } }));
target.dispatchEvent("sent");
export const id: string = new CustomEvent("sent", { detail: { id: 1 } }).detail.id;

const text = new TextDecoder("utf-8", { fatal: true }).decode(new TextEncoder().encode("a"));
export const decoded: number = text;

const lines = new ReadableStream<string>({
  start(queue) {
    queue.enqueue("a");
    queue.enqueue(1);
    queue.close();
  },
});
const lengths = lines.pipeThrough(
  new TransformStream<string, number>({
    transform(line, queue) {
      queue.enqueue(line.length);
      queue.enqueue(line);
    },
  }),
);
export const lengthReader: ReadableStreamDefaultReader<string> = lengths.getReader();

const file = new File(["a"], "a.txt", { type: "text/plain" });
export const size: string = file.size;
const form = new FormData();
form.append("file", file);
form.append("count", 1);
export const entry: string = form.get("file");

export async function digest(data: Uint8Array<ArrayBuffer>): Promise<string> {
  const id: number = crypto.randomUUID();
  return crypto.subtle.digest("SHA-256", data);
}

const failure = new DOMException("gone", "AbortError");
export const code: boolean = failure.code;
export const started: string = performance.now();
export const encoded: number = btoa("a");

const timer = setTimeout((name: string) => name.length, 10, "a");
clearTimeout(timer);
clearTimeout("a");
export const wait = new Promise((resolve) => setTimeout(resolve, 10));
queueMicrotask(1);
export const copy: { a: string } = structuredClone({ a: 1 });

export class Held implements Disposable {
  [Symbol.dispose](): number {
    return 1;
  }
}
export class Open implements AsyncDisposable {}
controller.signal.addEventListener("abort", (event) => {
  const kind: string = event.type;
  const wrong: number = event.type;
});
