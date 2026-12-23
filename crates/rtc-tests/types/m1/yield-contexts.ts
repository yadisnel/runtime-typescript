// What a generator yields takes the type the context expects of it.
type Step = { kind: "go" | "stop"; run(count: number): string };
declare function each(make: () => Generator<Step>): void; declare function later(make: () => AsyncGenerator<Step>): void;
each(function* () { yield { kind: "go", run: (count) => { const wrong: string = count; return wrong; } }; });
each(function* () { yield* [{ kind: "go", run: (count) => count.toFixed() }]; }); each(function* () { yield { kind: "wait", run: () => "" }; });
later(async function* () { yield { kind: "stop", run(count) { return count.toFixed(); } }; });
export const names: () => Generator<"a" | "b"> = function* () { yield "a"; yield "b"; };
export const others: () => Generator<"a" | "b"> = function* () { yield "c"; };
export const either: () => Generator<"a"> | string[] = function* () { yield "a"; };
declare function all<T>(make: () => Generator<T>): T[]; export const made: number[] = all(function* () { yield 1; yield 2; }); export const bad: string[] = all(function* () { yield 1; });
export const plain: () => Iterable<[number, string]> = function* () { yield [1, "a"]; }; export const swapped: () => Iterable<[number, string]> = function* () { yield ["a", 1]; };
export const text: () => Generator<"a"> | string = function* () { yield "a"; };
export const numbers: () => Generator<"a"> | number[] = function* () { yield "a"; };
