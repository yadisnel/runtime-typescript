function classify(n: number): string {
  switch (n) {
    case 0:
      return "zero";
    case 1: {
      const one: string = 1;
      return one;
    }
    default:
      return n.toFixd(1);
  }
}
function count(xs: number[]): number {
  let total = 0;
  for (let i = 0; i < xs.length; i++) {
    total += i;
  }
  do {
    total -= 1;
  } while (total > 100);
  outer: for (const x of xs) {
    if (x > 2) {
      continue outer;
    }
    total += x;
  }
  return total;
}
function risky(s: string): number {
  try {
    if (s.length === 0) {
      throw new Error("empty");
    }
    return s.lenght;
  } catch (e) {
    return 0;
  } finally {
    const done: boolean = "yes";
  }
}
const ro: { readonly a: number } = { a: 1 };
const rw: { a: number } = { a: 2 };
function either(c: boolean): void {
  const pick = c ? ro : rw;
  pick.a = 3;
}
export { classify, count, risky, either };
