// An indexed access type names something its object has (007 FR-001).

type Row = { id: 1; note?: string };
interface Shape {
  id: 1;
  next: Shape["id"];
  bad: Shape["none"];
}
class Box {
  items = [1];
  first: Box["items"][number] = 1;
  static unit = "kg";
}
type Known = [Row["id"], Row["note"], Shape["next"], Box["items"], (typeof Box)["unit"], Row["toString"]];
type Lacking = [Row["none"], Shape["none"], Box["none"], (typeof Box)["none"], Row["id" | "none"], Row["id"]["none"]];
type OfPrimitive = [string["length"], string[number], string[0], string["none"], number["none"]];

type Pair = [string, number];
type OfPair = [Pair[0], Pair[number], Pair["length"], Pair["1"], Pair[2], Pair["2"], Pair[-1], Pair[0 | 2]];
type Either = [boolean] | Pair;
type OfEither = [Either[1], Either[2], ([boolean] | [string, ...number[]])[7]];
type OfList = [string[][0], string[][number], string[]["none"], string[][string], []["length"], [][0]];

type OfKey = [Row[string], Row[number], Row[boolean], Row[null], Row[{ id: 1 }], Row[symbol], Row[1]];

type OfUnion = [(Row | Shape)["id"], (Row | Shape)["note"], (Row | null)["id"], (Row & Shape)["none"], unknown["id"]];
type OfNever = [never["id"], Row[never]];

// What a type parameter stands for is no error of the type that reads it.
type Value<T, K> = K extends keyof T ? T[K] : never;
type Rest<T extends unknown[]> = T extends [unknown, ...infer R] ? R[0] : never;
type Copy<T> = { [K in keyof T]: T[K] };
type OfGeneric = [Value<Row, "none">, Rest<[1]>, Copy<Row>["id"], Copy<Row>["none"], Partial<Row>["none"]];
type Parts = [Parameters<(a: number) => void>[0], Parameters<(a: number) => void>[1]];
type Some = { [K in "id" | "none"]: Row[K] };
type Every = { [K in keyof Row]: Shape[K] };

declare const known: Known;
const wrong: Row["none"] = 1;
const asText: string[][0] = 1;
void [known, wrong, asText, Box];
