// milestone: M1
class Countdown implements Iterable<number> {
  constructor(private readonly from: number) {}
  *[Symbol.iterator](): Iterator<number> {
    for (let i = this.from; i > 0; i--) {
      yield i;
    }
  }
  get [Symbol.toStringTag](): string {
    return "Countdown";
  }
}

class Meters {
  constructor(private readonly value: number) {}
  [Symbol.toPrimitive](hint: string): number | string {
    return hint === "string" ? `${this.value} m` : this.value;
  }
}

function main(): void {
  console.log([...new Countdown(3)].join(","));
  console.log(Object.prototype.toString.call(new Countdown(1)));
  const m = new Meters(5);
  console.log(`${String(m)}`, +m + 1);
}

main();
