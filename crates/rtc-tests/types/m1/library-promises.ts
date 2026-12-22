declare const later: Promise<number>;
const next: Promise<string> = later.then((n) => n.toFixed());
const bad: Promise<number> = later.then((n) => n.toFixed());
later.then((n) => n.length);
later.then(() => 1);
later.catch(() => "x").finally(() => undefined);
later.after();
const both = Promise.all([later, next]);
const settled = Promise.resolve(1);
async function read(): Promise<void> {
  const one: string = await settled;
  const [n, s] = await both;
  console.log(one, n.toFixed(), s.length);
}
const made = new Promise<number>((resolve, reject) => {
  resolve("1");
  reject(new Error("no"));
});
console.log(bad, read, made);
