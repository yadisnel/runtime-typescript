// Types that name themselves: in a part of theirs they are a reference; with nothing around they have no end.
type Recur<T> = (
    T extends (unknown[]) ? "list" : { [K in keyof T]?: Recur<T[K]> }
) | ['marker', ...Recur<T>[]];
declare function mk<T>(x: T): Recur<T>;
function joined<T>(l: Recur<T>[], m: Recur<T>): Recur<T> {
    const a: null = l;
    const b: null = m;
    return ['marker', ...l];
}
const c: null = mk({ a: 1 });
type Foo<T> = T extends unknown
  ? unknown extends `${infer $Rest}`
    ? Foo<T>
    : Foo<unknown>
  : unknown;
type Bar<T> = T extends unknown ? Bar<unknown> : 1;
const d: null = {} as Bar<string>;
declare function one<T>(l: Recur<T>): Recur<T>;
function a<T>(l: Recur<T>[]): void {
    const y: null = join(l);
    const z: null = one(l[0]!);
}
