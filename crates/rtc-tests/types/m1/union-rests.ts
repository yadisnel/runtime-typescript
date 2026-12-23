type Many = (...all: string[]) => string;
type Two = (a: string, b: string) => string;
type Late = (a: string, ...rest: number[]) => string;

export function calls(one: Many | Two, other: Many | Late, third: Two | Late): string {
  one("a");
  one("a", 1);
  one("a", "b", 3);
  other("a");
  other("a", 1);
  third("a", "b");
  return one("a", "b") + one("a", "b", "c");
}

function call(read: Late): string {
  return read("x", 1, 2);
}

export function contexts(): string[] {
  return [
    call((a, b, ...c) => a + `${b + c.length}`),
    call((a, b, ...c) => c),
    call((a, b, d, e, ...c: string[]) => c.join()),
    call((...all) => all[0]),
  ];
}
