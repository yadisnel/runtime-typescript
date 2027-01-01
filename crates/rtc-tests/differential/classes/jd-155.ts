// divergence: JD-155
// A spread of an object of a class seen through an interface copies what its getters give.
class Square {
  constructor(readonly side: number) {}
  get size(): number {
    return this.side * this.side;
  }
}

interface Sized {
  size: number | undefined;
  side: number;
}

export function run(): string {
  const shown: Readonly<Sized> = new Square(3);
  const copy = { ...shown };
  const { side, ...rest } = shown;
  return [copy.size, rest.size, side, Object.keys(copy).join()].join(" ");
}

console.log(run());
