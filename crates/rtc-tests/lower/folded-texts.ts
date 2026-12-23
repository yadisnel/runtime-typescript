// The concatenation of literals is one literal, and the halves of a character in two of them make it.
export function run(): string {
  const name = "x";
  const pair = "\ud83d" + "\ude00";
  const table = `<table>` + "<tr>" + "</tr>" + `</table>`;
  const mixed = "a" + "b" + name + ("c" + "d") + `${"e"}f${name}${"g"}${"h"}`;
  const nothing = "" + "";
  return [pair, table, mixed, nothing.length].join("|");
}
