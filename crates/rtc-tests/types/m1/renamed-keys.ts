// The names that as gives the keys of a mapped type that waits.
type Mapped2<K extends string> = { [P in K as `get${P}`]: { a: P } };
function f2<K extends string>(obj: Mapped2<K>, key: `get${K}`, k2: keyof Mapped2<K>, k: K) {
    const a: null = key;
    const b: null = k2;
    const c: null = obj[key];
    const d: null = `x${k}`;
    const e: null = obj;
}
type N<T> = { [K in keyof T as T[K] extends number ? K : never]: { min: number } };
function v<T extends object>(o: T, b: N<T>, s: string) {
  const f: null = b[s as keyof N<T>];
}
type Filter<T> = { [P in keyof T as T[P] extends string ? P : never]: T[P] };
type Modify<T> = { [P in keyof T as P extends string ? `is${P}` : P]: T[P] };
type Some<T> = { [P in keyof T as P extends string ? `is${P}` : never]?: T[P] };
function fun<T>(val: T): void {
  const x: Filter<T> = val;
  const y: Modify<T> = val;
  const z: Some<T> = val;
}
type IsList<T> = T extends unknown[] ? true : false;
function lists<T extends object, U extends string[], V extends string>(x: IsList<T>, y: IsList<U>, z: IsList<V>) {
  const a: true = x;
  const b: false = x;
  const c: true = y;
  const d: false = y;
  const e: false = z;
}
declare const l: number[];
const open: [string, ...number[]] = ["a", ...l];
const few: [string, number] = ["a", ...l];
