// What a cast asks a value of each kind.
type Level = 0 | 1;

interface Named {
  name: string;
}

class City implements Named {
  constructor(readonly name: string) {}
}

class Point {
  constructor(readonly x: number) {}
}

type Reply = { ok: true; value: number } | { ok: false; value: number } | Point | number[] | (() => number);

function named(place: City | Point | { name: string; size: number }): string {
  return (place as Named).name;
}

function value(reply: Reply): number {
  return (reply as { ok: true; value: number }).value;
}

function first(reply: Reply): number {
  return (reply as number[])[0]! + (reply as number[]).length;
}

function called(reply: Reply): number {
  return (reply as () => number)();
}

function level(given: Level | boolean): 1 | true {
  return given as 1 | true;
}

export function run(): string {
  let out = `${named(new City("Soria"))} ${named({ name: "Vigo", size: 3 })}`;
  out += ` ${value({ ok: true, value: 4 })} ${first([5, 6])} ${called(() => 8)}`;
  out += ` ${level(1)} ${level(true)} ${((new City("x") as Named) as City).name}`;
  const maybe: string | undefined = out.length > 0 ? "y" : undefined;
  return `${out} ${(maybe as string).length}`;
}
