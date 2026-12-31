// An equality tells of both of its operands what the type of the other one leaves, and `in` leaves nothing of a type that
// always has the key.
type Named = { name: string };
type Counted = { count: number };
interface Told { name: string; count?: number }
class Dog { bark = "loud"; }
class Cat { purr = "soft"; }

function both(left: string | number, right: string | boolean): void {
  if (left === right) {
    const texts: [string, string] = [left, right];
    const wrong: null = left;
    console.log(texts, wrong);
  } else {
    const same: [string | number, string | boolean] = [left, right];
    const narrower: [string, string] = [left, right];
    console.log(same, narrower);
  }
}
function chosen(value: string, among: "a" | "b", none: "c" | "d"): "a" | "b" {
  if (value === among) return value;
  if (among === none) {
    const never: never = among;
    return never;
  }
  return value;
}
function objects(left: Dog | null, right: Dog | undefined): Dog {
  if (left === right) return left;
  return left;
}
function turned(level: 1 | 2 | 3, other: 2 | 3 | 4): 2 | 3 {
  if (other !== level) return level;
  return level;
}
function literalFirst(kind: "a" | "b", only: "a"): "a" {
  if (only === kind) return kind;
  return kind;
}
function open<T>(value: T | undefined, other: T): T {
  if (value === other) return other;
  return value;
}
function always(value: Named, optional: Told, inherited: Dog & Named): void {
  if (!("name" in value)) {
    const never: never = value;
    console.log(never);
  }
  if (!("count" in optional)) {
    const never: never = optional;
    console.log(never);
  }
  if ("name" in inherited) console.log(inherited.name);
  else {
    const never: never = inherited;
    console.log(never);
  }
}
function parameter<T extends Named, U extends Named | Counted>(value: T, either: U): void {
  if ("name" in value) console.log(value.name);
  else {
    const never: never = value;
    console.log(never);
  }
  if ("name" in either) console.log("named");
  else {
    const never: never = either;
    console.log(never);
  }
}
const list: (Named | Counted)[] = [{ name: "a" }, { count: 2 }];
const counts: number[] = list.filter((one) => "count" in one).map((one) => one.count);
const pets: (Dog | Cat)[] = [new Dog(), new Cat()];
const loud: string | undefined = pets.find((pet) => "bark" in pet)?.bark;
const soft: string[] = pets.filter((pet) => !("bark" in pet)).map((pet) => pet.purr);
const wrong: Named[] = list.filter((one) => "count" in one);
export { both, chosen, objects, turned, literalFirst, open, always, parameter, counts, loud, soft, wrong };
