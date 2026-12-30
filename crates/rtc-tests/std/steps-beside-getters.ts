// The steps of an iterator beside a class whose getter `value` gives what the iterator never does: no step is one of its
// objects.
import type { i64 } from "rt:num";

class Local<T> {
  #held: T | undefined;

  constructor(held: T | undefined) {
    this.#held = held;
  }

  get value(): T | undefined {
    return this.#held;
  }
}

class Named {
  readonly name: string;

  constructor(name: string) {
    this.name = name;
  }

  get value(): string {
    return this.name;
  }
}

function joined(members: Map<string, null | boolean | number | string>): string {
  const all: string[] = [];
  for (const value of members.values()) {
    all.push(String(value));
  }
  return all.join();
}

/** Its objects may be of the second class, and never of the first one. */
function read(one: { readonly value: boolean | number | string }): string {
  return String(one.value);
}

export function run(): string {
  const members = new Map<string, null | boolean | number | string>([["a", null], ["b", true], ["c", "text"]]);
  const locals = [new Local<i64>(5), new Local<i64>(undefined)].map((local) => `${local.value}`);
  return [joined(members), ...locals, read(new Named("ana")), read({ value: false })].join("\n");
}
