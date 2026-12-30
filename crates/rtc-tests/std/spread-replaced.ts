// A key written after a spread replaces the one that the spread copies, also when its value is of another type.

interface Row {
  id: number;
  at: { day: number };
  tags: string[];
  note?: string;
}

class Clock {
  #reads = 0;
  hour = 7;

  get reads(): number {
    this.#reads += 1;
    return this.#reads;
  }
}

function keys(row: Row): string[] {
  const id = "seven";
  return [
    JSON.stringify({ ...row, at: 1 }),
    JSON.stringify({ ...row, id, tags: row.tags.length }),
    JSON.stringify({ ...row, at: row.at.day.toString(), note: 5 }),
    JSON.stringify({ note: "none", ...row, ["tags"]: null }),
  ];
}

function spreads(row: Row, other: { at: string; tags: boolean }, some: { id?: string }): string[] {
  return [
    JSON.stringify({ ...row, ...other }),
    JSON.stringify({ ...row, ...some }),
    JSON.stringify({ ...row, ...some, id: [1, 2] }),
    JSON.stringify({ ...new Clock(), hour: "late" }),
  ];
}

function counted(): string {
  let reads = 0;
  const source = {
    get value(): number {
      reads += 1;
      return reads;
    },
    other: 2,
  };
  const made = { ...source, value: "text" };
  return `${made.value} ${made.other} ${reads}`;
}

export function run(): string {
  const row: Row = { id: 7, at: { day: 3 }, tags: ["a", "b"] };
  const all = [...keys(row), ...spreads(row, { at: "now", tags: true }, { id: "x" }), counted()];
  return [...all, ...spreads({ ...row, note: "n" }, { at: "", tags: false }, {})].join("\n");
}
