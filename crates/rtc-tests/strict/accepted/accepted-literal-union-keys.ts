// milestone: M1
type Size = "s" | "m" | "l";

const prices: Record<Size, number> = { s: 1, m: 2, l: 3 };

function price(size: Size): number {
  return prices[size];
}

function main(): void {
  for (const size of ["s", "m", "l"] as const) {
    console.log(size, price(size));
  }
}

main();
