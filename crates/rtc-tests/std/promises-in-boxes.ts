// The methods of a class of promises, called through the same class of `unknown` (010 FR-013).

interface Answer {
  readonly ok: boolean;
}

class Box<T> {
  constructor(readonly value: T) {}

  is(other: T): boolean {
    return Object.is(this.value, other);
  }
}

function box<T>(value: T): Box<T> {
  return new Box(value);
}

async function text(): Promise<string> {
  return "a";
}

function asked(box: Box<unknown>, other: unknown): string {
  try {
    return String(box.is(other));
  } catch (error) {
    return error instanceof TypeError ? "another kind" : "another error";
  }
}

export async function run(): Promise<string> {
  const promise = text();
  const known = box(promise);
  const given: Answer = { ok: true };
  const object = box(given);
  const number = box(1);
  const boxes: Box<unknown>[] = [known, object, number];
  const answers = boxes.map((one) => `${asked(one, given)}, ${asked(one, 1)}, ${asked(one, promise)}`);
  return [...answers, known.is(promise), known.is(text()), await promise].join("\n");
}
