// milestone: M0
const SIZES = ["small", "medium", "large"] as const;
type Size = (typeof SIZES)[number];

const LIMITS = { small: 1, medium: 5, large: 10 } as const;

function limit(size: Size): number {
  return LIMITS[size];
}

function main(): void {
  for (const size of SIZES) {
    console.log(size, limit(size));
  }
  console.log(SIZES.length);
}

main();
