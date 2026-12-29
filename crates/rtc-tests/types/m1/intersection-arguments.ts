// An intersection given for another one tells each of its type parameters of the whole, not of what bounds the parts.

declare class Box<S extends object> {
  readonly state: S;
  get<K extends keyof S>(key: K): S[K];
}
interface Step<In extends object, Out extends object> {
  readonly step: (box: Box<In>) => Out;
}
declare function around<S extends object, Out extends object>(
  box: Box<S>,
  step: Step<S, Out>,
  inner: (box: Box<S & Out>) => number,
): number;

export function through<S extends object, Out extends object>(
  box: Box<S>,
  steps: Step<S, Out>,
  inner: (box: Box<S & Out>) => number,
): number {
  return around(box, steps, inner);
}

// The function that comes first tells the same.
declare function before<S extends object, Out extends object>(inner: (box: Box<S & Out>) => number, box: Box<S>, step: Step<S, Out>): S;
export function reversed<A extends object, B extends object>(inner: (box: Box<A & B>) => number, box: Box<A>, step: Step<A, B>): A {
  const wrong: string = before(inner, box, step);
  console.log(wrong);
  return before(inner, box, step);
}

// The part that is the same on both sides is left out of what the other one takes.
interface Named {
  name: string;
}
declare function rest<T>(value: T & Named): T;
export function named<U extends object>(value: U & Named): U {
  const wrong: string = rest(value);
  console.log(wrong);
  return rest(value);
}

declare function join<A, B>(value: A & B): [A, B];
export function joined<X extends { x: number }, Y extends { y: number }>(value: X & Y): number {
  const [a, b] = join(value);
  return a.x + b.y;
}
