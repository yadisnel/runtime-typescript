// Async generators (009 FR-006): each call of `next`, `return` and `throw` waits its turn, and gives a promise. The
// order of the lines is the one in which the microtasks run.
const lines: string[] = [];

function show(...values: unknown[]): void {
  lines.push(values.map((value) => (typeof value === "string" ? value : JSON.stringify(value))).join(" "));
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "no error";
}

export async function run(): Promise<string> {
  await steps();
  await queue();
  await ends();
  await delegates();
  await loops();
  await order();
  return lines.join("\n");
}

async function* numbers(from: number, to: number): AsyncGenerator<number, string, unknown> {
  show(`begin ${from}`);
  for (let n = from; n < to; n += 1) {
    await null;
    yield n;
  }
  return `to ${to}`;
}

async function steps(): Promise<void> {
  const it = numbers(1, 3);
  show("called");
  show(await it.next(), await it.next(), await it.next(), await it.next());
  show(String(it));
}

// The requests of a generator that is running wait in order.
async function* echo(): AsyncGenerator<string, string, string> {
  let last = "nothing";
  while (last !== "stop") {
    try {
      last = yield `after ${last}`;
    } catch (error) {
      last = messageOf(error);
    }
  }
  return "stopped";
}

async function queue(): Promise<void> {
  const it = echo();
  const all = [it.next("lost"), it.next("a"), it.throw(new Error("b")), it.next("stop"), it.next("late")];
  show(await Promise.all(all));
}

async function* guarded(): AsyncGenerator<string, string, unknown> {
  try {
    yield "one";
    yield "two";
  } finally {
    await null;
    show("closed");
  }
  return "end";
}

async function ends(): Promise<void> {
  const it = guarded();
  show(await it.next(), await it.return("given"), await it.next());
  const early = guarded();
  show(await early.return("early"), await early.next());
  const failed = guarded();
  await failed.next();
  try {
    await failed.throw(new Error("thrown"));
  } catch (error) {
    show(messageOf(error), await failed.next());
  }
  const unused = guarded();
  try {
    await unused.throw(new Error("before"));
  } catch (error) {
    show(messageOf(error), await unused.next());
  }
  // A promise that `yield` or `return` gets is waited for, and its error is thrown there.
  const rejected = waits();
  show(await rejected.next(), await rejected.next(), await rejected.next());
}

async function* waits(): AsyncGenerator<number, string, unknown> {
  yield Promise.resolve(7);
  try {
    yield Promise.reject(new Error("rejected"));
  } catch (error) {
    show("inside:", messageOf(error));
  }
  return Promise.resolve("done");
}

async function delegates(): Promise<void> {
  const it = outer();
  show(await it.next(), await it.next("x"), await it.next("y"), await it.next("z"), await it.next());
}

async function* outer(): AsyncGenerator<string | number, string, string> {
  const last = yield* echoed();
  yield* [1, Promise.resolve(2)];
  return last;
}

async function* echoed(): AsyncGenerator<string, string, string> {
  const sent = yield "sent?";
  return `sent ${sent}`;
}

async function loops(): Promise<void> {
  const seen: (string | number)[] = [];
  for await (const n of numbers(0, 3)) {
    seen.push(n);
  }
  for await (const value of [Promise.resolve("p"), "q"]) {
    seen.push(value);
  }
  for await (const text of guarded()) {
    seen.push(text);
    break;
  }
  show(seen);
  // Without an async iterator, the promises that the other one gives are waited for. One that is rejected closes it.
  try {
    for await (const value of promises()) {
      show("got", value);
    }
  } catch (error) {
    show("lost:", messageOf(error));
  }
  for await (const value of new Countdown(2)) {
    show("left", value);
  }
}

function* promises(): Generator<Promise<number>, void, unknown> {
  try {
    yield Promise.resolve(1);
    yield Promise.reject(new Error("no value"));
  } finally {
    show("closed too");
  }
}

class Countdown implements AsyncIterable<number> {
  constructor(private left: number) {}

  [Symbol.asyncIterator](): AsyncIterator<number> {
    return {
      next: async (): Promise<IteratorResult<number>> => {
        await null;
        this.left -= 1;
        return this.left < 0 ? { value: undefined, done: true } : { value: this.left, done: false };
      },
    };
  }
}

async function order(): Promise<void> {
  const ticks: string[] = [];
  const count = async (): Promise<void> => {
    for (let n = 0; n < 12; n += 1) {
      ticks.push(String(n));
      await null;
    }
  };
  const read = async (): Promise<void> => {
    for await (const value of two()) {
      ticks.push(value);
    }
    ticks.push("end");
  };
  await Promise.all([count(), read()]);
  show(ticks);
}

async function* two(): AsyncGenerator<string> {
  yield "a";
  yield "b";
}
