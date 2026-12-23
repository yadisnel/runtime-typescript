// An async generator waits for what it yields, so a promise of a value fits where the value does.
interface Broken {
  then(): void;
}
declare const broken: Broken;
declare const pending: Promise<number>;
async function* declared(): AsyncGenerator<number, void, unknown> {
  yield 1;
  yield pending;
  yield* [pending, 2];
  yield Promise.resolve("text");
  yield* [Promise.resolve("text")];
  yield { then: 1 };
}
async function* inferred() {
  yield pending;
  yield* [pending];
}
const asNumbers: AsyncGenerator<number, void, unknown> = inferred();
const asPromises: AsyncGenerator<Promise<number>, void, unknown> = inferred();
async function* refused(): AsyncGenerator<unknown, void, unknown> {
  yield broken;
}
function* together(): Generator<number, void, unknown> {
  yield pending;
}
async function* literal(): AsyncGenerator<{ kind: "a" | "b" }, void, unknown> {
  yield { kind: "a" };
  yield Promise.resolve({ kind: "b" });
}
console.log(declared, asNumbers, asPromises, refused, together, literal);
