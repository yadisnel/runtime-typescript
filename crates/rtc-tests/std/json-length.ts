// A `toJSON` that changes the list it is in: `JSON.stringify` reads the length once, before the first element.
import { stringify, stringify$2 } from "./rt:lang/json.ts";

type Change = (list: Changing[]) => void;

class Changing {
  #list: Changing[];
  #name: string;
  #change: Change;

  constructor(list: Changing[], name: string, change: Change) {
    this.#list = list;
    this.#name = name;
    this.#change = change;
  }

  toJSON(key: string): string {
    this.#change(this.#list);
    return `${this.#name}${key}`;
  }
}

function listOf(first: Change): Changing[] {
  const list: Changing[] = [];
  const nothing: Change = () => {};
  list.push(new Changing(list, "a", first), new Changing(list, "b", nothing), new Changing(list, "c", nothing));
  return list;
}

const changes: Change[] = [
  (list) => {
    list.push(new Changing(list, "new", () => {}));
  },
  (list) => {
    list.pop();
  },
  (list) => {
    list.length = 0;
  },
  (list) => {
    list.shift();
  },
];

export function run(): string {
  const lines: string[] = [];
  for (const change of changes) {
    lines.push(stringify(listOf(change)) ?? "nothing");
    const hidden: unknown = { list: listOf(change) };
    lines.push(stringify(hidden) ?? "nothing");
    lines.push(stringify$2(listOf(change), (_key, value) => value) ?? "nothing");
  }
  return lines.join("\n");
}
