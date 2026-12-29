// A type parameter keeps the literal given for it when its constraint has a primitive or a `keyof` anywhere in a union or
// an intersection (007 T006).

interface Values {
  one: number;
  two: string;
}

class Held<A extends object> {
  readonly #values: Partial<A> = {};

  set<K extends keyof A & string>(key: K, value: A[K]): K {
    this.#values[key] = value;
    return key;
  }
}

const held = new Held<Values>();
const key: "one" = held.set("one", 1);
held.set("one", "1");
held.set("two", 2);
held.set("three", 3);

function listed<K extends string | object>(value: K): K[] {
  return [value];
}
function maybe<K extends number | undefined>(value: K): K[] {
  return [value];
}
function loose<K extends object | null | { a: number }>(value: { of: K }): K[] {
  return [value.of];
}
function free<K>(value: K): K[] {
  return [value];
}

const text: "a"[] = listed("a");
const wrongText: "b"[] = listed("a");
const digit: 1[] = maybe(1);
const nothing: null[] = loose({ of: null });
const wide: "a"[] = free("a");
const wrongWide: 1[] = [...free(1)];

void [key, text, wrongText, digit, nothing, wide, wrongWide];
