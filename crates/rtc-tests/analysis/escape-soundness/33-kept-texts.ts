// A text that is kept says nothing of what is beside it, and what native code makes is with its texts.
interface Row {
  name: string;
  tags: string[];
}
const texts: string[] = [];
const rows: Row[] = [];

// The text of `name` is kept; the array and the object are not.
function beside(n: number): number {
  const names = [`a${n}`, `b${n}`];
  const row = { name: `c${n}`, tags: names };
  texts.push(row.name);
  return row.tags.length;
}

// It gives the caller a text of what it has.
function first(row: Row): string {
  return row.tags[0] ?? row.name;
}

function given(n: number): void {
  const row = { name: `d${n}`, tags: [`e${n}`] };
  texts.push(first(row));
}

// The pieces are with the array that `split` makes.
function pieces(text: string): void {
  const parts = text.split(",");
  texts.push(parts[0] ?? "");
}

// The row is kept, with everything it holds.
function whole(n: number): void {
  const row = { name: `f${n}`, tags: [`g${n}`] };
  texts.push(row.name);
  rows.push(row);
}

// The function that is kept holds the text, and not the array it came from.
const later: (() => string)[] = [];
function captured(n: number): void {
  const names = [`h${n}`];
  const name = names[0] ?? "";
  later.push(() => name);
}

// The server calls it for each request.
export function fetch(n: number): number {
  given(n);
  pieces("a,b");
  whole(n);
  captured(n);
  return beside(n);
}
