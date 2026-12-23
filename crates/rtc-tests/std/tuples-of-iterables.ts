// The pairs of a literal are the ones that the iterable has, whatever each of them is alone.
class Point {
  constructor(readonly x: number) {}
}

type Key = Point | number[] | string;

function joined(pairs: Iterable<readonly [Key, number | undefined]>): string {
  let out = "";
  for (const [key, value] of pairs) {
    out += typeof key === "string" ? key : key instanceof Point ? `P${key.x}` : `L${key.length}`;
    out += `${value} `;
  }
  return out;
}

export function run(): string {
  const point = new Point(1);
  const map = new Map<Key, string>([[point, "point"], [[1, 2], "list"], ["a", "text"]]);
  const lists: Iterable<[string, (number | string)[]]> = [["a", [1]], ["b", ["c"]]];
  let out = `${map.size} ${map.get(point)} ${map.get("a")} `;
  for (const [name, list] of lists) {
    list.push("z");
    out += `${name}${list.join("")} `;
  }
  return out + joined([[point, 1], [[3], undefined], (["b", 2])]) + joined([]);
}
