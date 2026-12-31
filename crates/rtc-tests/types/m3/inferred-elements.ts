// The object literals of a list have the properties of the others, also where the program infers the type of an element.
function listed<T>(rows: Iterable<T>): T[] {
  return [...rows];
}

function first<T extends object>(rows: readonly T[]): T | undefined {
  return rows[0];
}

export const inferred: number | undefined = listed([{ a: 1 }, {}])[0]?.a;
export const bounded: number | undefined = first([{ a: 1 }, {}])?.a;
export const wrong: string | undefined = first([{ a: 1 }, {}])?.a;

for (const row of new Set([{ a: 1 }, {}])) {
  const a: number | undefined = row.a;
  void a;
}

function rows<T>(table: { rows: T[] }): T[] {
  return table.rows;
}

function named<T extends { id: number }>(...lists: T[][]): T[] {
  return lists.flat();
}

export const inside: number | undefined = rows({ rows: [{ a: 1 }, {}] })[0]?.a;
export const beside: number | undefined = named([{ id: 1, x: 1 }, { id: 2 }])[0]?.x;
export const absent = named([{ id: 1, x: 1 }, { id: 2 }])[0]?.y;
