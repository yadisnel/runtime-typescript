// The parameters of a function whose context lists them with a type parameter or a tuple.
declare function f(x: (...a: [number]) => void): void;
f((a, b) => { const z: null = b; });
f((a, b = 2) => { const z: null = b; });
f((a, ...b) => { const z: null = b; });
f((a, b, c = 1) => {});
declare function mk<T extends readonly unknown[]>(f: (...a: T) => void): { x: T };
declare function mk2<T extends readonly unknown[]>(f: (...a: T) => void, ...a: T): T;
const p: null = mk2((s) => {});
const q: null = mk2((s: string) => {}, "x");
declare class G<T extends readonly unknown[]> { f: (...a: T) => void }
declare const g1: G<[string]>;
const g2: G<[string, boolean]> = g1;
const g3: G<[string]> = g2;
