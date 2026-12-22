// @throws: rt_index_gap_fail: 5 1
// A write beyond the end of an array throws, and names the index and the length.
export function run(): string {
  const items = [1];
  items[5] = 2;
  return "unreachable";
}
