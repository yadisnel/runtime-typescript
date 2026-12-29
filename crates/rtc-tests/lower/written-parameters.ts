// The arguments of a function called where it is written have the types of its parameters.
interface Row {
  name: string;
  shown: (value: string, at: number) => string;
}

export function run(): string {
  const one = ((row: Row) => row.shown(row.name, 1))({ name: "a", shown: (value, at) => `${value}${at}` });
  const two = ((f: (n: number) => number) => f(1))((n) => n + 1);
  const three = (function (list: string[], more: Row | null) {
    return `${list.length}${more === null}`;
  })([], null);
  const four = ((value, other: string[]) => `${value}${other.length}`)(4, []);
  return [one, two, three, four].join(" ");
}
