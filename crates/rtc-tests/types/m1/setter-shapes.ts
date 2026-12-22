// What a setter gives back, the setters whose name is computed, and the elements of an object literal read at once.
class Shelf {
  #kept = 0;
  set first(v: number) { this.#kept = v; return; }
  set second(v: number) { if (v > 1) { return this.#kept; } this.#kept = v; }
  set third(v: number) { [v].map((x) => { return x; }); }
  set #inner(v: number) { return v; }
  fill() { this.#inner = 1; }
}
const box = { set held(v: number) { return 2; } };
const label = "label";
class Tagged {
  get [label]() { return 1; }
  set [label](x) { box.held = x; }
  get ["a" + "b"]() { return 1; }
  set ["a" + "b"](x) {}
  [{ [1]: 1 }[0]]() {}
}
declare const word: string;
declare const count: number;
const absent: string = { a: 1 }["b"];
const some: string = { a: 1 }[word];
const other: number | undefined = ({ a: 1 })[count];
const there: number = { a: 1 }["a"];
export { Shelf, Tagged, absent, some, other, there };
const reach: string = box.held;
export { reach };
