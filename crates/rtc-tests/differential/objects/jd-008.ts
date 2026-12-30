// divergence: JD-008
// `==` converts its operands.

function same(one: number | string, other: number | string): boolean {
  return one == other;
}

console.log(same(1, "1"));
