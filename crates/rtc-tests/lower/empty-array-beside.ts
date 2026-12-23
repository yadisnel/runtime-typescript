// An `[]` beside an array, on each operator that joins two values.
interface Box {
  items?: number[];
}

function grown(items: number[] | undefined): number[] {
  const list = items ?? [];
  list.push(9);
  return list;
}

function either(items: string[] | null, more: boolean): string {
  const list = items || (more ? ["m"] : []);
  return list.map((item) => item + item).join("+");
}

function filled(box: Box): number {
  box.items ??= [];
  box.items.push(3);
  return (box.items ?? []).length;
}

function total(rows: readonly number[][]): number {
  let sum = 0;
  for (const value of rows[1] ?? []) {
    sum += value;
  }
  return sum;
}

export function run(): string {
  const given: readonly number[] = grown([1]).length > 1 ? [] : grown(undefined);
  return [
    grown([1]).join(),
    grown(undefined).join(),
    either(["a", "b"], false),
    either(null, true),
    either(null, false),
    `${filled({})} ${filled({ items: [1] })}`,
    `${total([[1], [2, 3]])} ${total([])}`,
    `${given.length}`,
  ].join(" ");
}
