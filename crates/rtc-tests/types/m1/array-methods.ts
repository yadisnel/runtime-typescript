// The methods of an array with the types the library gives them: each wrong annotation shows the inferred type.
const numbers = [1, 2, 3];
const fixed: readonly string[] = ["a", "b"];

const mapped: string = numbers.map((n) => n * 2);
const texts: number = numbers.map((n, index, all) => `${n + index + all.length}`);
const fromFixed: string = fixed.map((s) => s.length);
const pairs: string = fixed.map((s, i): [string, number] => [s, i]);
const written: string = numbers.map<boolean>((n) => n > 1);

const flatMapped: string = numbers.flatMap((n) => [n, n]);
const mixed: number = numbers.flatMap((n) => (n > 1 ? [`${n}`] : "one"));

const total: string = numbers.reduce((sum, n) => sum + n);
const seeded: string = numbers.reduce((sum, n) => sum + n, 0);
const joined: number = numbers.reduce((text, n) => text + n, "");
const counts: string = fixed.reduce<{ a: number }>((all, s) => ({ a: all.a + s.length }), { a: 0 });
const right: number = fixed.reduceRight((text, s) => text + s);
const rightSeeded: string = fixed.reduceRight((sum, s) => sum + s.length, 0);

const flat: string = [[1], [2, 3]].flat();
const twice: string = [[["a"]], [["b", "c"]]].flat(2);
const once: string = [[["a"]], [["b", "c"]]].flat();
const already: string = numbers.flat();

const chained: string = numbers.map((n) => `${n}`).filter((s) => s.length > 0).map((s) => s.length);
export {
  already, chained, counts, flat, flatMapped, fromFixed, joined, mapped, mixed, once, pairs, right, rightSeeded, seeded,
  texts, total, twice, written,
};
