// What a cast to a parameter, a field, a computed key and a base class need.
function none<T extends null | undefined>() { const x = {}; return x as T; }
class Hole { p!; q!: number; }
interface Keys { [1 + 1]: string; ["a"]: number; [-1]: number; ["b" + "c"]: string; }
class Pair<A, B> { constructor(readonly map: (value: A) => B) {} }
class Half extends Pair { constructor() { super(value => String(value)); } }
export { none, Hole, Half }; export type { Keys };
