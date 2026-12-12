const zero = 0;
const one = zero === 1;

function choose<T extends "a" | "b">(value: T): boolean {
  const allowed = value === "a";
  const never = value === "x";
  return allowed && never;
}

function overlap(left: "a" | "b", right: "b" | "c", other: "c" | "d"): boolean {
  return left === right || left === other;
}

let counter = 0;
counter += 1;
const plain = counter === 2;

enum Mode {
  On,
  Off,
}
function mode(value: Mode): boolean {
  return value === Mode.On || value === 0;
}

export { one, choose, overlap, plain, mode };

type Deferred<T> = [T extends string ? Deferred<T> : never][0];
type Listed<T> = { items: Listed<T>[] };

const fails = (): never => {
  throw new Error("always");
};
const inferred = function () {
  throw new Error("always");
};
const kept: never = inferred();
function declared() {
  throw new Error("always");
}
const notNever: never = declared();
if (fails()) {
  counter += 1;
}

export type { Deferred, Listed };
export { kept, notNever };

function takesNumbered(callback: (n: number) => number): number {
  return callback(1);
}
const bare = takesNumbered((n) => {
  return;
});
export { bare };
