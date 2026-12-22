class Counter {
  value = 0;
  up = (by: number): number => {
    this.value += by;
    return this.value;
  };
  static label = (text: string): string => text;
  test = (value: unknown): value is string => typeof value === "string";
}

const counter = new Counter();
counter.up("x");
counter.up();
const wrong: string = counter.up(1);
Counter.label(1);
counter.up(2).toFixed();
declare const some: unknown;
if (counter.test(some)) {
  some.length;
}
counter.up = (by: string): number => by.length;
