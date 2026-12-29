export function run(): string {
  const re = /a/g;
  const same = RegExp(re);
  const other = RegExp("b", "i");
  return `${same === re} ${other} ${RegExp(re, "") === re}`;
}
