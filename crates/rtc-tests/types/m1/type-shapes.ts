interface Callable {
  (value: number): string;
  method(): number;
  noReturn();
  readonly list: readonly number[];
}
declare const fn: Callable;
const called: number = fn(1);
type Handler = (event, count: number) => void;
type Frozen = Readonly<string[]>;
const frozen: Frozen = ["a"];
frozen.push("b");
class Counter {
  #count = 0;
  label = "counter";
  ratio = -1;
  ready = false;
  big = 10n;
  items = [1, "two"];
  made = new Date();
  template = `t`;
  bump(): number {
    return ++this.#count;
  }
}
const counter = new Counter();
const label: number = counter.label;
const ratio: string = counter.ratio;
const items: number[] = counter.items;
export { fn, called, frozen, counter, label, ratio, items };
export type { Handler };
