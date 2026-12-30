// An interface that extends a utility type has its properties, and a class that implements one must have them.
interface Row { id: number; name: string; at?: number }
interface Sizes extends Record<"width" | "height", number> { depth: number }
interface Short extends Pick<Row, "id" | "at"> { more: string }
interface Rest extends Omit<Row, "id"> { id: string }
interface Loose extends Partial<Row> { kind: string }
interface Wrong extends Record<"id", number> { id: string }
interface Open<T> extends Partial<T> { own: number }
interface Few extends Pick<Row> { own: number }
interface Unknown extends Pick<Row, "none"> { own: number }

const sizes: Sizes = { width: 1, height: 2, depth: 3 };
const missing: Sizes = { width: 1, depth: 3 };
const short: Short = { id: 1, more: "m" };
const rest: Rest = { id: "1", name: "n" };
const loose: Loose = { kind: "k" };
const wide: string = sizes.width;
const absent = short.name;
const at: number = loose.at;
class Held implements Record<"a" | "b", number> { a = 1; }
export { absent, at, Held, loose, missing, rest, short, sizes, wide };
export type { Few, Open, Unknown, Wrong };
