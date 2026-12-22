function key<T>(given?: T): string {
  return typeof given;
}
class Keyed<T> {
  [key<T>()](): void {}
  static [key<T>()](): void {}
  [key<string>()](): void {}
  [key<U>()]<U>(given: U): void {}
  held: T | undefined = undefined;
}
class Generic {
  [key<V>()]<V>(given: V): void {}
}
interface Member<T> {
  [key<T>()](): void;
  held: T;
}
function outer<T>(given: T): void {
  class Inner {
    [key<T>()](): void {}
  }
  new Inner();
}
outer(1);

function bodies(first: Local, second: typeof own): void {
  interface Local {
    a: 1;
  }
  const own: Local = { a: 1 };
  own;
}
const arrow = (first: Local): void => {
  type Local = 1;
  const own: Local = 1;
  own;
};
arrow;

const early = (() => {
  early;
  const later = () => early;
  later;
  return 1;
})();
const deferred = () => deferred;

function optional(a: number, b?: number, c?: { d: 1 }): void {}
optional(1, undefined, undefined);
optional(1, undefined, { d: 2 });
optional(1, "");
type Setter = { set x({ name: alias }: { name: string; o: typeof alias }) };
export { early, deferred };
