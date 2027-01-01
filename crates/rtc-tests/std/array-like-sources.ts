// What is made from an `ArrayLike`: an object that has an iterator gives what the iterator does, and any other its places.
class Own {
  readonly length = 2;
  readonly 0 = 7;
  readonly 1 = 8;

  *[Symbol.iterator](): Generator<number> {
    yield 1;
    yield 2;
    yield 3;
  }
}

/** A text, whose type says here only that it has places. */
const text: ArrayLike<string> = "x\u{1f600}z";
const pick = (count: number): ArrayLike<string> => count > 0 ? "pq" : ["r", "s"];

function numbers(source: ArrayLike<number>): string {
  const set = new Uint8Array(4);
  set.set(source, 1);
  return [
    Array.from(source, (value) => value ?? 0),
    Uint8Array.from(source),
    new Uint8Array(source),
    set,
  ].map((list) => list.join()).join(" ");
}

function raws(): string[] {
  return [
    String.raw({ raw: "xyz" }, 0, 1),
    String(String.raw({ raw: text }, 0, 1, 2).length),
    String.raw({ raw: pick(1) }, 0, 1),
    String.raw({ raw: pick(0) }, 0, 1),
  ];
}

export async function run(): Promise<string> {
  const bytes: ArrayLike<number> = new Uint8Array([4, 5]);
  return [
    Array.from(text).join(),
    Array.from(text, (value, at) => value + String(at)).join(),
    Array.from(pick(1)).join() + Array.from(pick(0)).join(),
    (await Array.fromAsync(text)).join(),
    Array.from(bytes).join(),
    numbers(bytes),
    numbers(new Own()),
    numbers({ length: 3, 0: 1, 1: 0, 2: 9 }),
    numbers([1, 2]),
    ...raws(),
  ].join("\n");
}
