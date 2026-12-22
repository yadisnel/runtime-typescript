// @throws: rt_index_gap_fail: 3 2
export function run(): string {
  const values = [1, 2];
  values.length = 3;
  return "unreachable";
}
