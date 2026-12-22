// @throws: x
export function run(): string {
  const read = (): string => x;
  const early = read();
  const x: string = "late";
  return early + x;
}
