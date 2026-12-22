interface R {
  method(this: this, n: number): void;
}
declare const r: R;
r.method(12);
r.method("a");
r.method();
declare function on(handler: (this: R, n: number) => string): void;
on((n) => n.toFixed());
on((n) => n.length);
declare const reader: Iterator<{ id: number }>;
const step: IteratorResult<{ id: number }> = { done: true, value: undefined };
const wrong: IteratorResult<{ id: number }> = { done: false, value: 1 };
const told = { done: true as const, value: 1 };
const yes: true = told.done;
let end = told.done;
end = false;
console.log(reader, step, wrong, yes, end);
