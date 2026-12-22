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

function loosen(): symbol {
  return key;
}
const loose = loosen();

class Keyed {
  [key](): number {
    return 1;
  }
  [Symbol.toStringTag] = "keyed";
  [Symbol.unscopables]: number = 0;
  [loose] = 1;
  [loosen()] = 2;
}

export { key, label, wrong, text, kind, made, isIt, inside, back, Keyed };

interface Marked {
  readonly [key]: string;
  [Symbol.toPrimitive]: number;
}
const marked: Marked = { [key]: "a", [Symbol.toPrimitive]: 1 };
const unmarked: Marked = { [Symbol.toPrimitive]: 1 };
export { marked, unmarked };
