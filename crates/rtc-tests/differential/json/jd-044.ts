// divergence: JD-044
// A reviver leaves no holes.

export function run(): string {
  const list: unknown = JSON.parse("[1,2,3]", (_, value) => value === 2 ? undefined : value);
  return Array.isArray(list) ? `${list.length} ${1 in list} ${list[1]}` : "no list";
}

console.log(run());
