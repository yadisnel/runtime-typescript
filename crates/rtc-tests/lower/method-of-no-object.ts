// A call of a generic method of a class whose objects the program never makes.
class Maker {
  #count = 0;

  made<T>(value: T, times: number = 1): T[] {
    this.#count += times;
    return [value];
  }
}

function used(maker: Maker): number {
  return maker.made({ all: ["a"] }).length;
}

export function run(): string {
  const all: Maker[] = [];
  return all.map(used).join() + "none";
}
