// A `let` without a type holds what each form of assignment gives it.
const lines: string[] = [];

function note(...values: (string | number | null | undefined)[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

type Row = { name: string; size: number };

function longest(rows: Row[]): string {
  let best;
  for (const row of rows) {
    if (best === undefined || row.size > best.size) {
      best = row;
    }
  }
  return best?.name ?? "empty";
}

function last(rows: Row[]): string {
  let found;
  for (const row of rows) {
    found = row;
  }
  if (found === undefined) {
    return "none";
  }
  return found.name;
}

function headOf(rows: Row[]): string {
  let row;
  let out = "";
  for (row of rows) {
    out += row.name;
  }
  return out;
}

function parts(): string {
  let first;
  let rest;
  let name;
  [first, ...rest] = [1, 2, 3];
  ({ name } = { name: "n" });
  return `${first} ${rest.length} ${name}`;
}

function changed(flag: boolean): string {
  let value;
  if (flag) {
    value = 1;
    value += 2;
    value++;
  } else {
    value = "a";
    value += "b";
  }
  return `${typeof value} ${value}`;
}

function filled(): string {
  let list;
  list ??= [1, 2];
  let text;
  text ||= "t";
  return `${list.length} ${text}`;
}

function chained(rows: Row[]): string {
  let best;
  for (const row of rows) {
    best = best === undefined || row.size > best.size ? row : best;
  }
  return best === undefined ? "none" : best.name;
}

const rows = [{ name: "x", size: 1 }, { name: "y", size: 3 }, { name: "z", size: 2 }];
note(longest(rows), longest([]), last(rows), last([]), headOf(rows));
note(parts(), changed(true), changed(false), filled(), chained(rows), chained([]));

let top;
for (const row of rows) {
  if (row.size > 1) {
    top = row;
  }
}
note(top?.name);
top = "text";
note(top.length);

export function run(): string {
  return lines.join("\n");
}

console.log(run());
