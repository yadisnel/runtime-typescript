// What a generic method of a union takes from a function whose result is another generic: the type arguments of each
// case, and none of the type parameters of the methods those cases have.
class Full<T> {
  constructor(readonly value: T) {}
  other<U, F>(_f: (e: never) => Full<U> | Empty<F>): Full<T | U> | Empty<F> { return this; }
}
class Empty<E> {
  constructor(readonly error: E) {}
  other<U, F>(f: (e: E) => Full<U> | Empty<F>): Full<U> | Empty<F> { return f(this.error); }
}
function full<T>(v: T): Full<T> | Empty<never> { return new Full(v); }
function empty<E>(e: E): Full<never> | Empty<E> { return new Empty(e); }
declare const box: Full<number> | Empty<{ at: number; text: string }>;
export const one: Full<string | number> | Empty<never> = box.other((p) => full(p.text));
export const two: Full<string | number> | Empty<string> = box.other((p) => (p.at > 0 ? full(p.text) : empty("start")));
export const wrong: null = box.other((p) => full(p.text));
declare const lone: Empty<string>;
export const three: Full<string> | Empty<string> = lone.other((e) => (e === "" ? full(e) : empty(e)));
export const wrongLone: null = lone.other((e) => (e === "" ? full(e) : empty(e)));
declare const given: Full<string> | Full<never>;
declare function parts<U, F>(f: () => Full<U> | Empty<F>): [U, F];
export const both: [string, unknown] = parts(() => given);
export const wrongParts: null = parts(() => given);
