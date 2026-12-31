// What the properties of an object are when it may be of many shapes: a class and its subclasses, errors, literals, and
// what has no shape of the program.
class Animal {
  legs = 4;
}
class Dog extends Animal {
  name = "Rex";
}
class Puppy extends Dog {
  weeks = 6;
}
class Refused extends Error {
  reason = "no";
}
const lines: string[] = [];

function keys(of: object): string {
  return Object.keys(of).join("+");
}

function shown(of: object): string {
  return JSON.stringify(of);
}

export function run(): string {
  const all: object[] = [
    new Animal(),
    new Dog(),
    new Puppy(),
    new Refused("a"),
    new Error("b"),
    new TypeError("c"),
    { x: 1, y: 2 },
    { x: "one" },
    { left: { x: 1, y: 2 }, right: null },
    [7, 8],
    ["a"],
    new Map([["k", 1]]),
  ];
  for (const one of all) {
    lines.push(`${keys(one)}|${shown(one)}`);
  }
  return lines.join("\n");
}
