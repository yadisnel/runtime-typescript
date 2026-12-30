// The type arguments of a call after `?.` reach the code that runs (007).
import { validate } from "rt:validate";

class Message {
  readonly #text: string;

  constructor(text: string) {
    this.#text = text;
  }

  json<T>(): T {
    return validate<T>(JSON.parse(this.#text));
  }

  list<T>(): T[] {
    return [];
  }
}

function idOf(one: Message | undefined): number | undefined {
  return one?.json<{ id: i32 }>().id;
}

function namesOf(one: Message | undefined): string {
  const names = one?.list<string>() ?? ["none"];
  names.push("last");
  return names.join(" ");
}

export async function run(): Promise<string> {
  const lines = [String(idOf(new Message("{\"id\":7}"))), String(idOf(undefined))];
  try {
    idOf(new Message("{\"id\":\"x\"}"));
  } catch (error) {
    lines.push(error instanceof Error ? error.name : "?");
  }
  lines.push(namesOf(new Message("")), namesOf(undefined));
  return lines.join("\n");
}
