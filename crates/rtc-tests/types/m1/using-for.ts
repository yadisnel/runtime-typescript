// The head of a loop declares what a using holds, which is a constant of the loop.
class Held {
  left = 2;
  [Symbol.dispose](): void {}
}
class Slow {
  async [Symbol.asyncDispose](): Promise<void> {}
}
for (using a = new Held(), b = null; a.left > 0; a.left--) {
  const text: string = a;
  a = new Held();
  console.log(b, text);
}
for (using c = { left: 1 }; ; ) {
  console.log(c);
}
function sync(): void {
  for (await using d = new Slow(); ; ) {
    console.log(d);
  }
}
async function waits(): Promise<void> {
  for (await using e = new Slow(); ; ) {
    console.log(e.left);
  }
}
console.log(a, sync, waits);
