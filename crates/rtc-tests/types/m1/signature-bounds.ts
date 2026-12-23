// A generic signature given where another is expected keeps the constraints of its type parameters (007 T006).

declare let anyText: <T extends string>(value: T) => T;
declare let oneText: <T extends "a">(value: T) => T;
declare let makes: <T>() => T;
declare let makesText: <T extends "a">() => T;
anyText = oneText;
oneText = anyText;
makes = makesText;
makesText = makes;

declare let takesText: (value: string) => string;
takesText = oneText;
takesText = anyText;
declare let givesText: () => string;
givesText = makesText;
declare let givesOther: () => "b";
givesOther = makesText;

declare let related: <T>(one: T, other: T) => T;
declare let bounded: <T, U extends T>(one: T, other: U) => U;
related = bounded;
bounded = related;

declare let reads: <T, K extends keyof T>(from: T, key: K) => T[K];
declare let readsAgain: <A, B extends keyof A>(from: A, key: B) => A[B];
reads = readsAgain;
readsAgain = reads;

interface Finds {
  find<T extends string>(): T;
}
class FindsOne implements Finds {
  find<T extends "a">(): T {
    throw new Error("none");
  }
}
void FindsOne;
