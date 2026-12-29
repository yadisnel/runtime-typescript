// The bytes that the cached results of a core may take (066 FR-002): the one read the longest ago goes first.
// @setting: cache.max_bytes=8000
import { cached } from "rt:cache";

const made: string[] = [];

const text = cached((name: string, length: number) => {
  made.push(name);
  return name.repeat(length);
});
const other = cached((name: string) => {
  made.push(`other ${name}`);
  return name.repeat(3000);
});

export async function run(): Promise<string> {
  await text("a", 3000);
  await text("b", 3000);
  // `a` is read, so `b` is the one that goes when `c` of the other function comes.
  await text("a", 3000);
  await other("c");
  await text("a", 3000);
  await other("c");
  await text("b", 3000);
  // It does not fit alone: it is given, not kept, and nothing goes to make room for it.
  const large = await text("d", 20_000);
  await text("d", 20_000);
  await text("b", 3000);
  return `${made.join(", ")}; ${large.length}`;
}
