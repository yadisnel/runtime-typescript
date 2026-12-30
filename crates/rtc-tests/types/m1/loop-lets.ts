// @filename: main.ts
type Row = { name: string; size: number };
declare function next(): Row | null;
export function after(rows: Row[]): number {
  let found;
  for (const row of rows) {
    found = row;
  }
  return found;
}
export function within(rows: Row[]): number {
  let best;
  let count = 0;
  for (const row of rows) {
    if (best !== undefined) {
      const name: number = best.name;
      best.nothing;
    }
    const own = { name: row.name, size: count };
    best = own;
    count += 1;
  }
  return count;
}
export function through(rows: Row[]): number {
  let first;
  let second;
  for (const row of rows) {
    const held: number = second;
    second = first;
    first = row;
  }
  return second;
}
export function whiles(): number {
  let row;
  while ((row = next()) !== null) {
    const name: number = row.name;
  }
  return row;
}
export function classic(): string {
  let last;
  for (let i = 0; i < 3; i++) {
    const before: string = last;
    last = i;
  }
  return last;
}
export function doing(): string {
  let last;
  do {
    last = next();
  } while (last !== null);
  return last;
}
export function nested(rows: Row[][]): number {
  let deep;
  for (const list of rows) {
    const before: number = deep;
    for (const row of list) {
      deep = row.name;
    }
  }
  return deep;
}
export function breaks(rows: Row[]): number {
  let found;
  for (const row of rows) {
    if (found) {
      const never: string = found;
    }
    if (row.size > 1) {
      found = row;
      break;
    }
  }
  return found;
}
export function nulls(rows: Row[]): number {
  let best = null;
  for (const row of rows) {
    if (best === null || row.size > best.size) {
      best = row;
    }
  }
  return best;
}
export function logical(): boolean {
  let list;
  list ??= [1, 2];
  return list;
}
export function joined(flag: boolean): boolean {
  let value;
  if (flag) {
    value = "a";
    value += "b";
  } else {
    value = 1;
    value += 2;
  }
  return value;
}
export function branch(flag: boolean): boolean {
  let value;
  if (flag) {
    value = 1;
  }
  return value;
}
export function sums(): boolean {
  let total;
  for (const n of [1, 2]) {
    total = total === undefined ? n : total + n;
  }
  return total;
}
export function unset(): boolean {
  let total;
  for (const n of [1, 2]) {
    total = total + n;
  }
  return total;
}
export function tried(): boolean {
  let row;
  try {
    row = next();
  } catch {
    return row;
  }
  return row;
}
export function returned(rows: Row[]) {
  let last;
  for (const row of rows) {
    if (last !== undefined) {
      return last;
    }
    last = row.size;
  }
  return "none";
}
export const text: string = returned([]);
export function heads(rows: Row[]): number {
  let row;
  for (row of rows) {
    const name: number = row.name;
  }
  return row;
}
export function grows(): boolean {
  let value;
  value = 1;
  value += "b";
  return value;
}
export function closes(): void {
  for (let x; x < 1;) {
    x = x + 1;
    (() => x)();
  }
  let y;
  for (const n of [1, 2]) {
    y = y + n;
    const reads = () => y;
    reads();
  }
}
export function chains(rows: Row[]): number {
  let label: string | null = null;
  let best;
  for (const row of rows) {
    const before: number = label;
    label = best === undefined ? null : best.name;
    best = row;
  }
  return label;
}
export function labels(rows: Row[][]): number {
  let found;
  outer: for (const list of rows) {
    for (const row of list) {
      if (row.size > 1) {
        continue outer;
      }
      found = row;
    }
    const last: number = found;
    found = null;
  }
  return found;
}
