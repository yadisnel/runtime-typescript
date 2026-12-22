function func2(): Promise<void> {
  return new Promise((resolve) => { resolve(null); });
}
function func3(): Promise<void> {
  return new Promise((resolve) => { resolve(); });
}
class B { static f(): Promise<void> { return new Promise((resolve) => { resolve(); }); } }
const c = class B { static f(): Promise<void> { return new Promise((resolve) => { resolve(); }); } }
abstract class S { abstract get<T extends string>(): T | Promise<T>; }
abstract class A2 extends S { abstract override get<T extends string>(): Promise<T>; }
declare function n1(): number | Promise<number>;
const g1: Promise<number> = Promise.resolve(n1());
interface Taker<T> { take: (value: T) => void; }
interface Pair<T> { take: (value: T) => void; give: () => T; }
interface Phantom<T> { id: number; }
interface Later<T> { rest: Partial<T>; }
declare const wide: Taker<string | number>;
declare const pair: Pair<string | number>;
declare const phantom: Phantom<string>;
declare const later2: Later<{ a: number }>;
const taker: Taker<string> = wide;
const badTaker: Taker<string | number | boolean> = wide;
const badPair: Pair<string> = pair;
const same: Phantom<number> = phantom;
const rest: Later<{ a: number; b: string }> = later2;
console.log(func2, func3, B, c, A2, g1, taker, badTaker, badPair, same, rest);
