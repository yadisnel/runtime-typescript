type Text = (value: string) => number;
declare const given: Text | undefined;
const either: Text = given || ((value) => value.length);
const nullish: Text = given ?? ((value) => value.length);
const last: Text = (console.log("x"), (value) => value.length);
const both: Text | false = Math.random() > 0.5 && ((value) => value.length);
const fallback = given || ((value) => value.length);
const untyped = Math.random() > 0.5 && ((value) => value);
let count = 0;
const comma = (count, 2);
const effect = (count++, 2);
const holder = { read: () => 1 };
const indirect = (0, holder.read)();
const nested = ((x: number) => x, count + 1, 3);
const minus: -1 = -1;
const plus: 1 = +1;
const wrong: 1 = -1;
((name, ...others) => console.log(name.length, others.length))("a", 1, 2);
((name) => console.log(name))();
(({ a }) => console.log(a))({ a: 1 });
(({ a = 1 }) => console.log(a))();
((name: string) => console.log(name))();
(function (first, second?) {
  console.log(first.toFixed(), second);
})(1);
async function waits(): Promise<Text> {
  return await ((value: string) => value.length);
}
function* sends() {
  const value = yield* [1];
  const sent = yield 1;
  return [value, sent];
}
export { either, nullish, last, both, fallback, untyped, comma, effect, indirect, nested, minus, plus, wrong, waits, sends };
