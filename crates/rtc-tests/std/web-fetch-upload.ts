// @http
// The body of a request that is a stream goes to the server while the program makes it.
import { AbortController } from "rt:web/abort";
import { TextDecoder, TextEncoder } from "rt:web/encoding";
import { fetchOver } from "rt:web/fetch";
import { Network } from "rt:web/network";
import { ReadableStream } from "rt:web/readable";
import { Request, type RequestParts } from "rt:web/request";
import type { Response } from "rt:web/response";

type Bytes = ReturnType<TextEncoder["encode"]>;

const SERVER = "http://127.0.0.1:8080";
const CHUNK = new TextEncoder().encode("x".repeat(65536));
const lines: string[] = [];
const local = new Network(true);

function send(path: string, body: ReadableStream<Bytes>, init: RequestParts = {}): Promise<
  Response
> {
  const parts = { method: "POST", ...init, body };
  return fetchOver(local, new Request(`${SERVER}${path}`, parts), parts);
}

function bytes(text: string): Bytes {
  return new TextEncoder().encode(text);
}

function streamOf(...texts: string[]): ReadableStream<Bytes> {
  let place = 0;
  return new ReadableStream<Bytes>({
    pull(controller) {
      const text = texts[place];
      place += 1;
      if (text === undefined) {
        controller.close();
      } else {
        controller.enqueue(bytes(text));
      }
    },
  });
}

/** `count` chunks, and what they say when nobody wants more. */
function many(count: number, cancelled: (reason: unknown) => void): ReadableStream<Bytes> {
  let made = 0;
  return new ReadableStream<Bytes>({
    pull(controller) {
      if (made === count) {
        controller.close();
        return;
      }
      made += 1;
      controller.enqueue(CHUNK);
    },
    cancel: (reason) => cancelled(reason),
  });
}

async function failure(asked: Promise<Response>): Promise<string> {
  try {
    return `no error: ${await (await asked).text()}`;
  } catch (error) {
    if (!(error instanceof Error)) {
      return "no error of the language";
    }
    const { cause } = error;
    return `${error.name} ${error.code} ${cause instanceof Error ? cause.message : "without a cause"}`;
  }
}

async function whole(): Promise<void> {
  lines.push(await (await send("/a", streamOf("in ", "parts"))).text());
  lines.push(await (await send("/a", streamOf())).text());
  lines.push(
    await (await send("/a", streamOf("ab", "c"), { headers: { "content-length": "3" } })).text(),
  );
  lines.push(`put ${await (await send("/a", streamOf("x"), { method: "PUT" })).text()}`);
  const gone = await send("/to/303?/a", streamOf("y"));
  lines.push(`${gone.redirected} ${await gone.text()}`);
}

/** The program makes the second chunk when it has the answer to the first one. */
async function whileItIsMade(): Promise<void> {
  const answered = Promise.withResolvers<void>();
  let made = 0;
  const body = new ReadableStream<Bytes>({
    async pull(controller) {
      made += 1;
      if (made === 1) {
        controller.enqueue(bytes("first"));
        return;
      }
      await answered.promise;
      controller.enqueue(bytes("second"));
      controller.close();
    },
  });
  const answer = await send("/echo", body);
  const decoder = new TextDecoder();
  for await (const part of answer.body ?? []) {
    lines.push(decoder.decode(part));
    answered.resolve();
  }
}

async function large(): Promise<void> {
  const answer = await send("/count", many(512, () => lines.push("cancelled")));
  lines.push(await answer.text());
}

async function cancelled(): Promise<void> {
  const controller = new AbortController();
  const reasons: string[] = [];
  let count = 0;
  const body = new ReadableStream<Bytes>({
    pull(given) {
      count += 1;
      if (count === 3) {
        controller.abort(new Error("no more"));
        return new Promise<void>(() => {});
      }
      given.enqueue(CHUNK);
      return Promise.resolve();
    },
    cancel(reason) {
      reasons.push(reason instanceof Error ? reason.message : "no reason");
    },
  });
  try {
    await send("/count", body, { signal: controller.signal });
    lines.push("no error");
  } catch (error) {
    lines.push(error instanceof Error ? error.message : "no error of the language");
  }
  await new Promise<void>((resolve) => {
    setTimeout(() => resolve(), 1);
  });
  lines.push(reasons.join());
}

async function broken(): Promise<void> {
  const fails = new ReadableStream<Bytes>({
    pull(controller) {
      controller.error(new Error("the source fails"));
    },
  });
  lines.push(await failure(send("/a", fails)));
  for (const texts of [["a"], ["ab", "cd"]]) {
    const headers = { "content-length": "3" };
    lines.push(await failure(send("/a", streamOf(...texts), { headers })));
  }
  // The answer comes before the end of the body, which nobody takes then.
  const stopped = Promise.withResolvers<string>();
  const early = await send("/early", many(100_000, () => stopped.resolve("stopped")));
  lines.push(`${early.status} ${await early.text()} ${await stopped.promise}`);
}

export async function run(): Promise<string> {
  await whole();
  await whileItIsMade();
  await large();
  await cancelled();
  await broken();
  return lines.map((line) => line.trimEnd()).join("\n");
}
