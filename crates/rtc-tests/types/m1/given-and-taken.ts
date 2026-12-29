// What a call gives for a type parameter decides over what a function given to it takes, when the first fits the second.

class Box<S extends object = object, A extends object = object> {
  readonly #held: unknown[] = [];
  get state(): S {
    throw new Error(`${this.#held.length}`);
  }
  get<K extends keyof S>(key: K): S[K] {
    return this.state[key];
  }
  set<K extends keyof A & string>(key: K, value: A[K]): void {
    this.#held.push(key, value);
  }
}
type Step<In extends object, Out extends object> = (box: Box<In, Out>) => Promise<string> | string;
interface Middleware<In extends object = object, Out extends object = object> {
  readonly step: Step<In, Out>;
  readonly adds: readonly string[];
}
declare function through<S extends object, Out extends object>(
  box: Box<S>,
  steps: Middleware<S, Out> | readonly Middleware[],
  inner: (box: Box<S & Out>) => Promise<string>,
): Promise<string>;
declare const roles: Middleware<{ user: string }, { roles: string[] }>;
declare const wider: Box<{ user: string; hits: number }>;
export const a = through(wider, roles, async ({ state }) => `${state.user} ${state.hits} ${state.roles.length}`);
export const b = through(wider, roles, async (box) => box.get("user") + box.get("roles").join());
export const c = through(wider, roles, async (box) => box.get("other"));

// Without a value that fits, what is taken decides.
declare function call<T>(take: (value: T) => void, value: T): T;
declare const text: (value: string) => void;
declare const either: string | number;
export const d = call(text, either);
export const e: number = call((value: string | number) => console.log(value), 1);
export const f: "a" = call(text, "a");

// Of two functions, the parameter is what both take.
declare function both<T>(one: (value: T) => void, other: (value: T) => void): T;
declare const wide: (value: string | number) => void;
export const g: boolean = both(wide, text);
export const h: boolean = both(text, wide);

// A method takes either way, as the value that it is.
interface Taker<T> {
  take(value: T): void;
}
declare function given<T>(taker: Taker<T>, value: T): T;
declare const taker: Taker<string | number>;
export const i: boolean = given(taker, "a");

// The properties of a part without the key say nothing of the whole.
declare function held<S extends object>(box: Box<S>, inner: (box: Box<S & { roles: string[] }>) => number): void;
held(wider, (box) => box.get("user"));
held(wider, (box) => box.get("roles"));
held(wider, (box) => box.get("hits"));
