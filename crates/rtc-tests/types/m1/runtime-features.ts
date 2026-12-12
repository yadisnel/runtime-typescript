enum Color {
  Red,
  Green = 5,
  Blue,
}
enum Mode {
  Read = "r",
  Write = "w",
}
const c: Color = Color.Green;
const n: number = Color.Blue;
const s: string = Mode.Read;
const wrongMode: Mode = "r";
const missing = Color.Purple;
const name: string = Color[0];
function counter(): () => number {
  let count = 0;
  return () => {
    count += 1;
    return count;
  };
}
const next = counter();
const value: string = next();
async function load(): Promise<number> {
  return 1;
}
async function use(): Promise<void> {
  const loaded: string = await load();
  const raw: number = load();
}
function* numbers(): Generator<number, void, unknown> {
  yield 1;
  yield "two";
}
for (const item of numbers()) {
  const doubled: string = item * 2;
}
function risky(): number {
  try {
    throw new Error("x");
  } catch (e) {
    const message: string = e.message;
    return 0;
  } finally {
    console.log("done");
  }
}
function* echo() {
  yield 1;
  const back = yield 2;
  return back;
}
export { echo, c, n, s, wrongMode, missing, name, value, use, risky };
