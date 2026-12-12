const key: unique symbol = Symbol();
const label: symbol = Symbol.iterator;
const wrong: number = Symbol.dispose;
const text: string | undefined = label.description;

function kind(value: symbol | string): string {
  if (typeof value === "symbol") {
    return "symbol";
  }
  return value;
}

const made = new Symbol();
const isIt = Symbol.iterator instanceof Object;
const inside = "a" in Symbol.toPrimitive;
const fromKey: symbol = key;
const back: string = Symbol.keyFor(fromKey);

class Keyed {
  [key](): number {
    return 1;
  }
}

export { key, label, wrong, text, kind, made, isIt, inside, back, Keyed };
