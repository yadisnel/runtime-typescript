// The streams that a page listens to (044 FR-009): the events of the values, the end, the errors, a client that connects
// again with the id of the last value that it got, and one that leaves.
// @filename: a.server.ts
import { HashMap } from "rt:collections";
import { type Ctx, FnError, stream } from "rt:http";

interface Tick {
  at: i32;
  text?: string;
}

export const seen: string[] = [];

export const ticks = stream(async function* (ctx, { to }: { to: i32 }): AsyncGenerator<Tick> {
  const last = ctx.headers.get("last-event-id");
  let from: i32 = 1;
  while (last !== null && `${from - 1}` !== last) {
    from += 1;
  }
  try {
    for (let at: i32 = from; at <= to; at += 1) {
      yield at === 2 ? { at, text: "two\nlines" } : { at };
    }
  } finally {
    seen.push(`end of ${to}`);
  }
}, { id: ({ at }) => `${at}` });

export const texts = stream(async function* (_: Ctx, input: string): AsyncGenerator<string | undefined> {
  yield input;
  yield undefined;
});

export const broken = stream(async function* (_: Ctx, isKnown: boolean): AsyncGenerator<i32> {
  yield 1;
  if (isKnown) {
    throw new FnError(410, "ERR_OVER", "It is over", { fields: new HashMap([["a", ["b"]]]) });
  }
  throw new TypeError("a secret");
});

// @filename: main.ts
import { Ctx } from "rt:http";
import { withFunctions } from "rt:http/functions";
import { broken, seen, texts, ticks } from "./a.server.ts";

const HOST = "https://a.example";

const app = withFunctions([
  { name: "ticks", label: "a.server.ts#ticks", of: ticks },
  { name: "texts", label: "a.server.ts#texts", of: texts },
  { name: "broken", label: "a.server.ts#broken", of: broken },
], { fetch: () => new Response("page") });

// The compiler writes the code of the inputs and the outputs for an application.
export default app;

async function asked(path: string, init: RequestInit = {}): Promise<Response> {
  const ctx = Ctx.of(new Request(HOST + path, init), {});
  return await app.fetch(ctx.req, ctx);
}

const input = (value: unknown): string => encodeURIComponent(JSON.stringify(value) ?? "");

async function shown(path: string, init: RequestInit = {}): Promise<string> {
  const answer = await asked(path, init);
  const { headers } = answer;
  return [
    `${path} ${answer.status} ${headers.get("content-type")} ${headers.get("cache-control")}`,
    await answer.text(),
  ].join("\n");
}

/** What a client that reads one value and leaves gets. */
async function left(): Promise<string> {
  const { body } = await asked(`/_rt/fn/ticks?i=${input({ to: 1000 })}`);
  const reader = body?.getReader();
  const first = await reader?.read();
  await reader?.cancel();
  return new TextDecoder().decode(first?.value);
}

export async function run(): Promise<string> {
  const out = [
    await shown(`/_rt/fn/ticks?i=${input({ to: 3 })}`),
    await shown(`/_rt/fn/ticks?i=${input({ to: 3 })}`, { headers: [["last-event-id", "2"]] }),
    await shown(`/_rt/fn/ticks?i=${input({ to: "3" })}`),
    await shown(`/_rt/fn/ticks?i=${input({ to: 3 })}`, { method: "POST" }),
    await shown(`/_rt/fn/texts?i=${input("a\nb")}`),
    await shown(`/_rt/fn/broken?i=${input(true)}`),
    await shown(`/_rt/fn/broken?i=${input(false)}`),
    await left(),
  ];
  return `${out.join("\n")}\n${seen.join("\n")}`;
}
