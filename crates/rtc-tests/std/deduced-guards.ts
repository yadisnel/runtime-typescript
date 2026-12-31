// The functions that tell the type of their parameter without writing it: what they leave is read as that type.
type Named = { name: string };
type Counted = { count: number };
type Circle = { kind: "circle"; r: number };
type Square = { kind: "square"; side: number };
type Good = { ok: true; value: string };
type Bad = { ok: false; error: string };
class Dog { bark = "loud"; }
class Cat { purr = "soft"; }

function show(...values: unknown[]): string {
  return values.map((value) => JSON.stringify(value)).join(" ");
}
function shared(left: string | number, right: string | boolean): string {
  if (left === right) return left.toUpperCase() + right.length;
  return "none";
}

function added(list: () => Counted[]): string {
  let sum = "";
  try {
    for (const one of list()) sum += one.count.toFixed(1);
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another error";
  }
  return sum;
}

export function run(): string {
  const out: string[] = [];
  const list: (Named | Counted | null)[] = [{ name: "a" }, { count: 2 }, null, { count: 3 }];
  out.push(show(list.filter((one) => one !== null && "count" in one).map((one) => one.count + 1)));
  const pets: (Dog | Cat)[] = [new Cat(), new Dog()];
  out.push(show(pets.find((pet) => "bark" in pet)?.bark, pets.filter((pet) => pet instanceof Cat).map((pet) => pet.purr)));
  const shapes: (Circle | Square)[] = [{ kind: "circle", r: 2 }, { kind: "square", side: 3 }];
  out.push(show(shapes.filter((shape) => shape.kind !== "circle").map((shape) => shape.side * 2)));
  const results: (Good | Bad)[] = [{ ok: true, value: "yes" }, { ok: false, error: "no" }];
  out.push(show(results.filter((one) => one.ok).map((one) => one.value.length)));
  out.push(show(results.filter((one) => !one.ok).map((one) => one.error.toUpperCase())));
  const letters: ("a" | "b" | "c")[] = ["a", "b", "c", "b"];
  const rest: ("b" | "c")[] = letters.filter((letter) => letter !== "a");
  out.push(show(rest));
  const mixed: (string | number | undefined)[] = ["x", 1, undefined, "y"];
  out.push(show(mixed.filter((one) => typeof one === "string").map((one) => one.repeat(2))));
  out.push(show(mixed.filter((one) => one !== undefined).length));
  out.push(show(shared("abc", "abc"), shared(1, true), shared("1", "2")));

  // An object of the narrower type may have the key without saying it: the guard goes by the object, and its use as the
  // other type throws, as with a guard that writes its type.
  const real = { name: "long", count: "x" + String(1) };
  const hidden: Named = real;
  const both: (Named | Counted)[] = [{ count: 2 }, hidden];
  out.push(added(() => both.filter((value) => "count" in value)));
  out.push(added(() => both.filter((value): value is Counted => "count" in value)));
  return out.join("\n");
}
