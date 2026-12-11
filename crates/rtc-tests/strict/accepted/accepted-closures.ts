// milestone: M1
function counter(start: number): { next: () => number; reset: () => void } {
  let current = start;
  return {
    next: () => ++current,
    reset: () => {
      current = start;
    },
  };
}

function compose<A, B, C>(f: (a: A) => B, g: (b: B) => C): (a: A) => C {
  return (a) => g(f(a));
}

function main(): void {
  const c = counter(10);
  console.log(c.next(), c.next());
  c.reset();
  console.log(c.next());
  const inc = (x: number): number => x + 1;
  const twice = (x: number): number => x * 2;
  console.log(compose(inc, twice)(5), compose(twice, inc)(5));
  const adders = [1, 2, 3].map((n) => (x: number) => x + n);
  console.log(adders.map((add) => add(10)).join(","));
}

main();
