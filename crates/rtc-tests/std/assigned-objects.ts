// `Object.assign` onto an object literal gives a new object with the properties of all of them, the last value of each.
interface Place {
  readonly x: number;
  readonly name?: string;
}

function moved(place: Place, by: { readonly x: number } | undefined): { x: number } & Place {
  return Object.assign({ x: 0 }, place, by);
}

const base = { size: 1, label: "base" };

export function run(): string {
  const two = Object.assign({}, { a: 1 }, { b: "two" });
  const copy = Object.assign({}, base);
  copy.size += 1;
  const kept = Object.assign({ list: [1] }, base, { label: "last" });
  kept.list.push(2);
  return [
    `${two.a} ${two.b} ${Object.keys(two).join()}`,
    `${copy.size} ${base.size} ${copy === base}`,
    JSON.stringify(kept),
    JSON.stringify(moved({ x: 1, name: "here" }, { x: 5 })),
    JSON.stringify(moved({ x: 1 }, undefined)),
  ].join("\n");
}
