// A type parameter that an `AsyncIterable` gives: from an async generator, and from an object with an iterator of its own.
interface Tick {
  at: number;
}

async function first<T>(source: () => AsyncIterable<T>, show: (value: T) => string): Promise<string> {
  for await (const value of source()) {
    return show(value);
  }
  return "nothing";
}

class Countdown {
  constructor(readonly from: number) {}

  async *[Symbol.asyncIterator](): AsyncGenerator<Tick> {
    for (let at = this.from; at > 0; at -= 1) {
      yield { at };
    }
  }
}

export async function run(): Promise<string> {
  const texts = [
    await first(async function* (): AsyncGenerator<Tick> {
      yield { at: 1 };
    }, ({ at }) => `at ${at}`),
    await first(async function* () {
      yield "text";
    }, (text) => `the ${text}`),
    await first(() => new Countdown(3), (tick) => `from ${tick.at}`),
  ];
  return texts.join(", ");
}
