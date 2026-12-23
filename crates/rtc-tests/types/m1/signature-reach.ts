// The parameters of a function are not in the reach of its type parameters, only of its other types.
function direct<T extends typeof size>(size: T): T {
  return size;
}
function taken<T extends typeof part>({ part }: { part: T }): T {
  return part;
}
function beside<T>(size: T, other: typeof size): T {
  return other ?? size;
}
const outer = 1;
function around<T extends typeof outer>(inner: T): typeof inner {
  return inner;
}
class Holder {
  held<T extends typeof given>(given: T): T {
    return given;
  }
}
const arrow = <T extends typeof late>(late: T): T => late;
// Called where it is written, a function without an argument for a parameter gets `undefined` (TS18048).
export const none = ((left?) => left + 1)();
export const some = ((left?) => left + 1)(1);
export const pair = ((left, right?) => left + right)(1);
export const all = [direct(1), taken({ part: 1 }), beside(1, 2), around(1), new Holder().held(1), arrow(1)];
