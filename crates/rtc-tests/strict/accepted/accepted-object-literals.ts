// milestone: M0
interface Counter {
  count: number;
  readonly doubled: number;
  label: string;
}

function makeCounter(start: number): Counter {
  let label = "counter";
  return {
    count: start,
    get doubled(): number {
      return this.count * 2;
    },
    get label(): string {
      return label;
    },
    set label(value: string) {
      label = value.toUpperCase();
    },
  };
}

function main(): void {
  const c = makeCounter(5);
  c.count += 1;
  c.label = "renamed";
  console.log(c.count, c.doubled, c.label);
  const short = { a: 1, b: "two" };
  console.log(short.a, short.b);
}

main();
