const key = "a";
const other = 2;
let text = "a";
const make = () => "a";
enum Name {
  A = "a",
  B = "b",
}
const { [key]: byConst, [Name.B]: byEnum } = { a: 1, b: "b" };
const { ["a"]: byText, ["c"]: missing } = { a: 1 };
const { [text]: open } = { a: 1 };
const { [make()]: made } = { a: 1 };
const { [{}]: noIndex } = { a: 1 };
const { [other]: element, 0: first, ...rest } = [1, 2, 3];
const { [text]: letter } = [1, 2, 3];
function untyped({ x = 1, y: { z = "z" } = {}, plain }) {
  return [x, z, plain];
}
function computed({ [text]: value = 1 }) {
  return value;
}
interface Show {
  show: (x: number) => string;
  size: "s" | "m";
}
function annotated({ show = (x) => x, size = "l" }: Show) {
  return show(1) + size;
}
function fits({ show = (x) => x.toFixed(), size: renamed = "m" }: Show) {
  return show(1) + renamed;
}
function pair([a, b] = [1, "two"]) {
  return a.toFixed() + b.toUpperCase();
}
function inKeys<T extends string>(name: T, table: { [K in T]: number }) {
  const { [name]: value } = table;
  return value;
}
const returns: (x: number) => string = (x) => x;
const nested: { run: () => string } = { run: () => 1 };
export { byConst, byEnum, byText, missing, open, made, noIndex, element, first, rest, letter };
export { untyped, computed, annotated, fits, pair, inKeys, returns, nested };
