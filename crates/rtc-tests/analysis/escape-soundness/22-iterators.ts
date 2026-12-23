// An iterator of the program, a string conversion and a disposal are calls the language makes.
interface Row {
  n: number;
}
const seen: unknown[] = [];
class Rows {
  [Symbol.iterator](): Iterator<Row> {
    const step = { done: true as const, value: undefined };
    seen.push(this);
    return { next: () => step };
  }
}
class Named {
  text = "t";
  toString(): string {
    seen.push(this);
    return this.text;
  }
}
class Resource {
  open = true;
  [Symbol.dispose](): void {
    seen.push(this);
  }
}
// The server calls it for each request.
export function fetch(): number {
  let count = 0;
  for (const row of new Rows()) {
    count += row.n;
  }
  const label = `${new Named()}`;
  using resource = new Resource();
  return count + label.length + (resource.open ? 1 : 0);
}
