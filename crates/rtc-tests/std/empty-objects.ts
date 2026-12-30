// A value of type `{}` where an `object` is asked for (009 FR-001): in a list, in a tuple and in a property.

export function run(): string {
  const empty = {};
  const list: object[] = [empty, [1], {}];
  const pairs: [object, number][] = [
    [empty, 1],
    [{}, 2],
  ];
  const set = new Set<object>([empty, {}]);
  const map = new Map<object, string>([[empty, "first"]]);
  const holder: { held: object } = { held: empty };
  const [first] = pairs;
  return [
    list.length,
    list[0] === empty,
    first !== undefined && first[0] === empty,
    set.has(empty),
    map.get(empty),
    map.has({}),
    holder.held === empty,
  ].join(" ");
}
