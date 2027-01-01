// `Object.assign` onto an object literal gives a new object with the properties of all of them, the last value of each.
interface Place {
  readonly x: number;
  readonly name?: string;
}

function moved(place: Place, by: { readonly x: number } | undefined): { x: number } & Place {
  return Object.assign({ x: 0 }, place, by);
}

const base = { size: 1, label: "base" };

/** The first object has a value that the result has no room for, and another one takes its place. */
function numbered(name: string | number, by: { readonly name: number }): { name: number; size: number } {
  return Object.assign({ name, size: 1 }, by);
}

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
    `${numbered("text", { name: 5 }).name + 1} ${JSON.stringify(numbered(2, { name: 3 }))}`,
  ].join("\n");
}
