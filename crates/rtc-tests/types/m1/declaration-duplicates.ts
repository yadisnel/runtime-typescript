enum Repeated {
  First,
  Second,
  First,
}

type Shape = { size: number };
interface Shape {
  label: string;
}

export interface Mixed {
  size: number;
}
interface Mixed {
  label: string;
}

interface Keys {
  [Symbol.iterator]: string;
  [Symbol.iterator]: string;
}

const key = "named";
const unknownKey: string = "other";
const literal = {
  [key]: 1,
  [unknownKey]: missingName,
};
const named: number = literal.named;

function* generator() {
  let received;
  received = yield 1;
  const keyed = { [yield 2]: 0 };
  const method = {
    [yield 3]() {
      return 1;
    },
    *[yield 4]() {
      yield 5;
    },
  };
  return [keyed, method];
}

export { Repeated, named, generator };
export type { Shape, Keys };
