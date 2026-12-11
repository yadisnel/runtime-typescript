// milestone: M1
async function* countdown(from: number): AsyncGenerator<number> {
  for (let i = from; i > 0; i--) {
    await Promise.resolve();
    yield i;
  }
}

async function main(): Promise<void> {
  const seen: number[] = [];
  for await (const n of countdown(3)) {
    seen.push(n);
  }
  console.log(seen.join(","));
  for await (const v of [Promise.resolve("a"), Promise.resolve("b")]) {
    console.log(v);
  }
}

void main();
