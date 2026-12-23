// A default reads the parameters after it only from a function that runs once they are bound (TS2373, TS2372).
const count = "outer";
function deferred(read = () => count, count = 1): number {
  return read() + count;
}
function fields(make = class { value = count; static own = count; }, count = 1): number {
  return new make().value + count;
}
function method(holder = { [key]() { return key; } }, key = "k"): string {
  holder;
  return key;
}
function direct(first = second, second = 1): number {
  return first + second;
}
function called(first = (() => second)(), second = 1): number {
  return first + second;
}
function itself(value: number = value): number {
  return value;
}
function parts(read = (): number => left + right, { left, right }: { left: number; right: number } = { left: 1, right: 2 }): number {
  return read() + left + right;
}
function outer(text = count, other = 1): string {
  return text + other;
}
export const all = [deferred(), fields(), method(), direct(), called(), itself(), parts(), outer()];
function typed(read = () => size.length, size = 1): number {
  return read() + size;
}
function pieces(read = () => whole.length, { whole }: { whole: boolean } = { whole: true }): number {
  return read() + (whole ? 1 : 0);
}
function circle(read = () => back, back = () => read): number {
  read;
  back;
  return 1;
}
export const more = [typed(), pieces(), circle()];
