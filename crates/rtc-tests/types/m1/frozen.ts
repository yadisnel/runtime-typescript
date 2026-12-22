const call = Object.freeze(function (a: number, b: string): boolean {
  return a > b.length;
});
call(1);
const list = Object.freeze([1, 2, 3]);
list[0] = 1;
list.push(1);
const options = Object.freeze({ a: 1, b: "s", c: true, nested: { x: 1 } });
options.b = "s";
options.nested.x = 2;
const one: 1 = options.a;
const other: "t" = options.b;
let held = options.b;
held = "t";
const plain = { a: 1 };
const frozen = Object.freeze(plain);
frozen.a = 1;
class Made {
  constructor(readonly size: number) {}
}
const Same = Object.freeze(Made);
new Same("");
export { one, other, held };
