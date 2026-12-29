// The instances of a generic with a type worked out from its parameters (`S[K]`) relate by how it uses each of them.

class Box<P extends object = object, S extends object = object, A extends object = object> {
  readonly #held: unknown[] = [];
  readonly params: P;
  constructor(params: P) {
    this.params = params;
  }
  get state(): S {
    throw new Error(`${this.#held.length}`);
  }
  get<K extends keyof S>(key: K): S[K] {
    return this.state[key];
  }
  set<K extends keyof A & string>(key: K, value: A[K]): void {
    this.#held.push(key, value);
  }
  step$<T extends object, B extends object>(): Box<P, T, B> {
    return new Box<P, T, B>(this.params);
  }
}
type Next = () => Promise<string>;
type Step<In extends object, Out extends object> = (box: Box<object, In, Out>, next: Next) => Promise<string> | string;
interface Middleware<In extends object = object, Out extends object = object> {
  readonly step: Step<In, Out>;
  readonly adds: readonly string[];
}
async function through<S extends object, Out extends object>(
  box: Box<object, S>,
  steps: Middleware<S, Out> | readonly Middleware[],
  inner: (box: Box<object, S & Out>) => Promise<string>,
): Promise<string> {
  console.log(steps);
  return inner(box.step$<S & Out, object>());
}
declare const step: Middleware<{ user: string }, { roles: string[] }>;
declare const other: Box;
declare const known: Box<object, { user: string }>;
export const a = through(other, step, () => Promise.resolve(""));
export const b: Middleware<object, { roles: string[] }> = step;
export const c: Box<object, { user: string }> = other;
export const d = through(known, step, (box) => Promise.resolve(box.get("user") + box.get("roles").join()));

// A function in a property takes what it is given; a method takes either way.
interface Reader<T extends object> {
  readonly read: <K extends keyof T>(from: T, key: K) => T[K];
}
interface Loose<T extends object> {
  read<K extends keyof T>(from: T, key: K): void;
}
interface Named {
  name: string;
}
interface Aged extends Named {
  age: number;
}
declare const ofNamed: Reader<Named>;
declare const ofAged: Reader<Aged>;
declare const looseNamed: Loose<Named>;
declare const looseAged: Loose<Aged>;
export const e: Reader<Aged> = ofNamed;
export const f: Reader<Named> = ofAged;
export const g: Loose<Aged> = looseNamed;
export const h: Loose<Named> = looseAged;

// Only given, only taken, and both.
interface Source<T> {
  readonly next: () => T;
  readonly part: () => Partial<T>;
}
interface Sink<T> {
  readonly put: (value: T) => void;
  readonly patch: (value: Partial<T>) => void;
}
interface Cell<T> extends Source<T>, Sink<T> {}
declare const sourceNamed: Source<Named>;
declare const sourceAged: Source<Aged>;
declare const sinkNamed: Sink<Named>;
declare const sinkAged: Sink<Aged>;
declare const cellNamed: Cell<Named>;
declare const cellAged: Cell<Aged>;
export const i: Source<Named> = sourceAged;
export const j: Source<Aged> = sourceNamed;
export const k: Sink<Aged> = sinkNamed;
export const l: Sink<Named> = sinkAged;
export const m: Cell<Named> = cellAged;
export const n: Cell<Aged> = cellNamed;
