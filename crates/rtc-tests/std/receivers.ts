// @environment
// Functions that declare the type of `this`, called in every way.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
class Box {
  held = 1;
  tag = "b";
  static made = 0;
}
interface Access<T> {
  read?(this: T): number;
  write?(this: T, value: number): void;
}
function readBox(this: Box, extra: number, ...more: number[]): number {
  return this.held + extra + more.length;
}
const later = function (this: Box, value: number): () => number {
  this.held = value;
  return () => this.held * 2;
};
const box = new Box();
say(readBox.call(box, 5), readBox.apply(box, [1, 2, 3]), readBox.bind(box)(7), readBox.bind(box, 1, 2)(3));
const twice = later.call(box, 21);
box.held += 1;
say(twice());
const holder = { held: 9, tag: "h", readBox, later };
say(holder.readBox(1, 1, 1), holder.later(4)(), holder.held);
const access: Access<Box> = {
  read() {
    return this.held + 100;
  },
  write(value) {
    this.held = value;
    this.tag = `w${value}`;
  },
};
access.write?.call(box, 33);
say(access.read?.call(box), box.tag);
function each<T>(self: T, all: ((this: T) => void)[]): void {
  for (const one of all) one.call(self);
}
const steps: ((this: Box) => void)[] = [
  function () { this.held++; },
  () => { box.tag += "!"; },
  function (this: Box) { say("step", this.held, this.tag); },
];
each(box, steps);
each<typeof Box>(Box, [function () { this.made += 5; say(this.made, new this().tag); }]);
function text(this: string, n: number): string { return this.slice(n); }
say(text.call("receiver", 3));
function maybe(this: number | undefined): string { return this === undefined ? "none" : `n${this}`; }
say(maybe.call(undefined), maybe.call(4));
function* count(this: Box, to: number): Generator<number> { for (let i = 0; i < to; i++) yield this.held + i; }
say([...count.call(box, 3)].join());
async function wait(this: Box): Promise<string> { await null; return this.tag; }
wait.call(box).then((v) => { say(v); });
class Counter {
  count = 0;
  add(by: number): number { this.count += by; return this.count; }
}
const loose: (this: Counter, by: number) => number = new Counter().add;
const counter = new Counter();
say(loose.call(counter, 3), loose.call(counter, 4), counter.count);
const nested = function (this: Box): string {
  const inner = function (this: Counter): number { return this.count; };
  return [this.tag, inner.call(counter)].map((one) => `${one}/${this.held}`).join(" ");
};
say(nested.call(box));
export function run(): string { return lines.join("\n"); }
