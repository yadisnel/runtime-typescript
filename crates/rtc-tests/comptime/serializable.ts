// Results of every serializable type of the language.
class Point {
  #label = "p";
  constructor(readonly x: number, readonly y: number) {}
  label(): string { return this.#label; }
}
interface Tree { value: string; children: Tree[] }

export const numbers = comptime(() => [1, 2.5, -0]);
export const pair = comptime((): [string, bigint] => ["a", 10n]);
export const nothing = comptime((): string | null | undefined => null);
export const point = comptime(() => new Point(1, 2));
export const tree = comptime((): Tree => ({ value: "a", children: [{ value: "b", children: [] }] }));
export const map = comptime(() => new Map<string, Set<number>>([["a", new Set([1])]]));
export const day = comptime(() => new Date(0));
export const bytes = comptime(() => new Uint8Array([1, 2, 3]));

class Named extends Point {
  constructor(readonly name: string) { super(3, 4); }
  override label(): string { return this.name + super.label(); }
}
interface Ring { id: number; next?: Ring }

const origin: Point = comptime((): Point => new Named("sub"));
const ring = comptime((): Ring => {
  const first: Ring = { id: 1 };
  first.next = { id: 2, next: first };
  return first;
});
const mixed = comptime((): (string | number | boolean | null | undefined | bigint)[] => ["é\n", 0.5, true, null, undefined, 2n ** 70n]);
const flags = comptime((): { on: boolean; level?: number; note: string | number }[] => [
  { on: true, note: "x" },
  { on: false, level: 0, note: 7 },
]);
const maybe = comptime((): number | undefined => undefined);
const given = comptime((): number | undefined => 3);
const nested = comptime(() => comptime(() => 20) + 1);

function scaled(by: number): number {
  const factor = comptime(() => numbers.length);
  const twice = comptime(() => factor * 2);
  return by * twice;
}

export function run(): string {
  const lines = [
    `${numbers.join()} ${Object.is(numbers[2], -0)}`,
    `${pair[0]} ${pair[1]} ${nothing}`,
    `${point.x + point.y} ${point.label()} ${origin.label()} ${origin instanceof Named}`,
    `${tree.value} ${tree.children[0]?.value} ${tree.children[0]?.children.length}`,
    `${map.size} ${map.get("a")?.has(1)} ${map.get("b")}`,
    `${day.toISOString()} ${bytes.join("-")}`,
    `${ring.next?.id} ${ring.next?.next === ring}`,
    mixed.map((value) => `${typeof value}:${String(value)}`).join("|"),
    flags.map((flag) => `${flag.on}${flag.level}${flag.note}`).join(),
    `${maybe} ${given} ${nested} ${scaled(5)}`,
  ];
  return lines.join("\n");
}
