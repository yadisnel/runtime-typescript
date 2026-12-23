// Two classes of one line of inheritance, each with a private member of the same name: they are two members.

class Base {
  #count = 1;

  #step(): number {
    return 10;
  }

  bump(): number {
    this.#count += this.#step();
    return this.#count;
  }

  static sees(value: Base): number {
    return value.#count;
  }
}

class Derived extends Base {
  #count = "own";

  #step(): string {
    return "!";
  }

  label(): string {
    this.#count += this.#step();
    return this.#count;
  }
}

class Last extends Derived {
  #count = true;

  flip(): boolean {
    this.#count = !this.#count;
    return this.#count;
  }
}

export function run(): string {
  const value = new Last();
  const parts = [value.bump(), value.label(), value.flip(), value.bump(), value.label(), value.flip()];
  return `${parts.join()} ${Base.sees(value)}`;
}
