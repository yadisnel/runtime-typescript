// `sse`: the fields of the events, the comments, the errors and a client that leaves.
import { Ctx, HttpError } from "rt:http";
import { sse, type SseEvent } from "rt:sse";
import { Duration } from "rt:time";

interface Price {
  symbol: string;
  cents: i32;
}

const seen: string[] = [];

function ctx(): Ctx {
  return Ctx.of(new Request("https://a.example/prices"), {});
}

async function* prices(): AsyncGenerator<SseEvent<Price> | Price> {
  yield { symbol: "A", cents: 1 };
  yield { data: { symbol: "B", cents: 2 }, id: "b\n2", event: "ch\range", retry: Duration.millis(1500) };
}

async function* texts(): AsyncGenerator<string> {
  yield "one\ntwo\r\nthree\rfour";
  yield "";
}

async function* failing(isKnown: boolean): AsyncGenerator<i32> {
  yield 1;
  throw isKnown ? new HttpError(410, "It is over") : new TypeError("a secret");
}

async function* endless(): AsyncGenerator<i32> {
  try {
    for (let at: i32 = 1;; at += 1) {
      yield at;
    }
  } finally {
    seen.push("the source has ended");
  }
}

async function* unwritten(): AsyncGenerator<i32> {
  try {
    yield 1;
    yield 2;
  } finally {
    seen.push("so has the one of a wrong value");
  }
}

function wrong(): string {
  throw new HttpError(410, "There is no text");
}

async function* slow(): AsyncGenerator<i32> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 60);
  });
  yield 1;
}

async function shown(name: string, answer: Response): Promise<string> {
  return `-- ${name} ${answer.status}\n${await answer.text()}`;
}

async function left(): Promise<string> {
  const reader = sse(ctx(), endless()).body?.getReader();
  const first = await reader?.read();
  await reader?.cancel();
  return new TextDecoder().decode(first?.value);
}

function refused(): string {
  try {
    sse(ctx(), texts(), { heartbeat: Duration.ZERO });
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? error.message : "another error";
  }
}

export async function run(): Promise<string> {
  const { headers } = sse(ctx(), texts());
  const beats = await sse(ctx(), slow(), { heartbeat: Duration.millis(15) }).text();
  const out = [
    ["content-type", "cache-control", "x-accel-buffering"].map((name) => headers.get(name)).join(" "),
    await shown("events", sse(ctx(), prices(), { retry: Duration.seconds(2) })),
    await shown("texts", sse(ctx(), texts())),
    await shown("serialize", sse(ctx(), prices(), { serialize: ({ symbol, cents }) => `${symbol}=${cents}` })),
    await shown("known", sse(ctx(), failing(true))),
    await shown("unknown", sse(ctx(), failing(false))),
    `-- left\n${await left()}`,
    await shown("wrong", sse(ctx(), unwritten(), { serialize: wrong })),
    `-- comments ${beats.startsWith(":\n\n:\n\n")} ${beats.endsWith("\n\ndata: 1\n\n")}`,
    refused(),
    ...seen,
  ];
  return out.join("\n");
}
