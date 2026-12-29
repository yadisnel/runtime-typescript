// Each result has a part that cannot be written in the executable.
interface Route { path: string; handler: { run: () => void } }
class Holder { constructor(readonly target: WeakRef<object>) {} }

export const closure = comptime(() => () => 1); // @error: not-serializable `` () => number
export const promise = comptime(async () => 1); // @error: not-serializable `` Promise<number>
export const field = comptime((): Route => ({ path: "/", handler: { run() {} } })); // @error: not-serializable `handler.run` () => void
export const list = comptime((): Route[] => []); // @error: not-serializable `[].handler.run` () => void
export const second = comptime((): [number, symbol] => [1, Symbol.iterator]); // @error: not-serializable `[1]` symbol
export const values = comptime(() => new Map<string, () => void>()); // @error: not-serializable `` () => void
export const weak = comptime(() => new Holder(new WeakRef({}))); // @error: not-serializable `target` WeakRef<object>
export const anything = comptime((): unknown => 1); // @error: not-serializable `` unknown
export const byObject = comptime(() => new Map([[{ a: 1 }, 1]])); // @error: not-serializable `` { a: number; }
export const byEither = comptime((): { of: Set<string | number[]> } => ({ of: new Set(["a"]) })); // @error: not-serializable `of` string | number[]
