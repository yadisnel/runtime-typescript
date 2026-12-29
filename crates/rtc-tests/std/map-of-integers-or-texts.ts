// @environment
// A method that takes `string | i64` is not looked for in a class whose method takes `f64`, and the other way round.
class Texts {
  readonly held: (string | i64)[] = [];

  put(value: string | i64): void {
    this.held.push(value);
  }
}

class Numbers {
  readonly held: f64[] = [];

  put(value: f64): void {
    this.held.push(value);
  }
}

function copy<V>(held: V[]): Map<string, V> {
  const out = new Map<string, V>();
  held.forEach((value, at) => {
    out.set(`${at}`, value);
  });
  return out;
}

function fill(texts: { put(value: string | i64): void }, numbers: { put(value: f64): void }): void {
  texts.put("a");
  texts.put(9007199254740993);
  numbers.put(0.5);
}

export async function run(): Promise<string> {
  const mixed: (string | i64)[] = ["a", 9007199254740993];
  const halves: f64[] = [0.5];
  const [texts, numbers] = [new Texts(), new Numbers()];
  fill(texts, numbers);
  const maps = [...copy(mixed).values()].join() + " " + [...copy(halves).values()].join();
  return `${maps} ${texts.held.join()} ${numbers.held.join()}`;
}
