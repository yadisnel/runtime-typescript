// milestone: M1
function* range(from: number, to: number): Generator<number, string, void> {
  for (let i = from; i < to; i++) {
    yield i;
  }
  return "done";
}

function* fibonacci(): Generator<number> {
  let [a, b] = [0, 1];
  while (true) {
    yield a;
    [a, b] = [b, a + b];
  }
}

function main(): void {
  console.log([...range(0, 4)].join(","));
  const it = range(5, 6);
  console.log(JSON.stringify(it.next()), JSON.stringify(it.next()));
  const fib: number[] = [];
  for (const n of fibonacci()) {
    if (n > 50) {
      break;
    }
    fib.push(n);
  }
  console.log(fib.join(" "));
}

main();
