// A generic method called through a type whose method is not generic.
interface Shower {
  show(value: number): string;
}

class Any {
  show<T>(value: T): string {
    return `any ${value}`;
  }
}

class Doubled {
  show(value: number): string {
    return `doubled ${value * 2}`;
  }
}

export function shown(shower: Shower, value: number): string {
  return shower.show(value);
}

export function each(): string {
  const showers: Shower[] = [new Any(), new Doubled()];
  let out = "";
  for (const shower of showers) {
    out += `${shown(shower, 3)};`;
  }
  return out;
}

export function run(): string {
  return each();
}
