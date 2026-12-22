// `as` to a subclass or to a member of a union checks the value; a cast that only forgets something checks nothing.
class Dog {
  name = "Rex";
  bark(): string {
    return "guau";
  }
}

class Puppy extends Dog {
  override bark(): string {
    return "yip";
  }
}

type Figure = { kind: "circle"; radius: number } | { kind: "square"; side: number };

function bark(dog: Dog): string {
  return (dog as Puppy).bark();
}

function count(value: string | number | null): number {
  return (value as number) + 1;
}

export function run(): string {
  const wide = 3 as number | string;
  const letters = ["a", "b"] as const;
  const figure: Figure = letters.length > 1 ? { kind: "circle", radius: 2 } : { kind: "square", side: 1 };
  let out = `${bark(new Puppy())} ${count(4)} ${wide} ${letters[1]}`;
  out += ` ${(figure as { kind: "circle"; radius: number }).radius}`;
  const maybe = (out.length > 3 ? "x" : undefined) as string;
  return `${out} ${maybe}${<string | number>wide}`;
}
