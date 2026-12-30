// Arrays that begin as a `[]` without a type, which have the one of what the program puts in them (007 FR-002).
function known(list: string[]): string {
  return list.join("+");
}

function like<T>(got: ArrayLike<T>, wanted: ArrayLike<T>): boolean {
  return got.length === wanted.length && got[0] === wanted[0];
}

function sum(list: readonly number[]): number {
  return list.reduce((total, n) => total + n, 0);
}

function pushed(): string {
  const names = [];
  for (const name of ["b", "a"]) {
    names.push(name);
  }
  names.unshift("c");
  names.sort();
  return `${known(names)} ${like(names, ["a", "x", "y"])} ${names.length}`;
}

function byIndex(): string {
  const squares = [];
  for (let i = 0; i < 4; i += 1) {
    squares[i] = i * i;
  }
  return `${sum(squares)} ${squares.map((n) => n + 1).join()}`;
}

function mixed(): string {
  const parts = [];
  parts.push(1, "two");
  parts.push(...[true, false]);
  parts.push(...[...[null], 3]);
  return parts.map((part) => typeof part).join();
}

function objects(): string {
  const rows = [];
  for (const id of [1, 2]) {
    rows.push({ id, tags: [`t${id}`] });
  }
  return rows.map((row) => `${row.id}${known(row.tags)}`).join();
}

function generic<T>(values: Iterable<T>): T[] {
  const list = [];
  for (const value of values) {
    list.push(value);
  }
  return list;
}

function again(): string {
  let list = [];
  list.push("a");
  const before = known(list);
  list = [];
  list.push("b", "c");
  return `${before} ${known(list)}`;
}

function assigned(): string {
  let list = [];
  list = ["x", "y"];
  return known(list);
}

function empty(): number {
  const list = [];
  return list.length;
}

const atModule = [];
atModule.push(3, 4);
const total = sum(atModule);

export function run(): string {
  return [
    pushed(),
    byIndex(),
    mixed(),
    objects(),
    known(generic(new Set(["p", "q"]))),
    sum(generic([1, 2, 3])),
    again(),
    assigned(),
    empty(),
    total,
  ].join("\n");
}
