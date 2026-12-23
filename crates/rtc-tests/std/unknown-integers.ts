// @environment: the integers of a list that is read as one of any type.
function shown(value: unknown): string {
  if (Array.isArray(value)) {
    return value.map((item: unknown) => shown(item)).join(" ");
  }
  return typeof value === "number" ? `${value}` : typeof value === "string" ? value : typeof value;
}

export function run(): string {
  const words: u32[] = [4294967295, 1];
  const longs: u64[] = [9223372036854775808, 2];
  const ints: i32[] = [-1, 1];
  const fars: i64[] = [-2, 2];
  const pair: [u32, i32] = [4294967295, -1];
  const optional: (u32 | undefined)[] = [4294967295, undefined];
  const mixed: (u32 | string)[] = [4000000000, "text"];
  const word: u32 = 3000000000;
  const lists = [shown(words), shown(longs), shown(ints), shown(fars), shown(pair), shown(optional), shown(mixed)];
  return `${lists.join("|")}|${shown(word)}`;
}
