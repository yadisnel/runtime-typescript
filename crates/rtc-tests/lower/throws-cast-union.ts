// @throws: rt_cast_fail: "a" | 1
type Part = 1 | 2 | "a" | "b" | null;

function known(part: Part): 1 | "a" {
  return part as 1 | "a";
}

export function run(): string {
  return `${known(1)} ${known("a")} ${known("b")}`;
}
