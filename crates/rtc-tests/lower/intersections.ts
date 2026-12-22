interface Named {
  name: string;
}
interface Aged {
  age: number;
}
type Id = string & { readonly mark?: "id" };

function described<T>(value: T): string {
  if (typeof value === "string") {
    return "s" + value;
  }
  if (typeof value === "number") {
    return "n" + value / 2;
  }
  return "other";
}

function filled<T extends string | undefined>(value: T): string {
  if (value === undefined) {
    return "none";
  }
  return value + "!";
}

function sized<T extends string | number>(value: T): number {
  return typeof value === "number" ? value + 1 : 0;
}

function both(value: Named & Aged): string {
  return value.name + value.age;
}

function sum<T extends Named>(value: T & Aged): string {
  const plain: T = value;
  return plain.name + (value.age + 1);
}

function marked(id: Id): string {
  return id + "2";
}

export function run(): string {
  const person = { name: "ana", age: 41 };
  return (
    described("ab") + described(3) + described(true) + filled("x") + filled(undefined) + sized("abc") + sized(4) +
    both(person) + sum(person) + marked("k1")
  );
}
