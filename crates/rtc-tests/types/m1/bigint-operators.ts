// The arithmetic of `bigint`: what each operator gives, and what it does not take.
function unary<T extends bigint, U extends bigint | number, V extends number>(
  a: bigint,
  b: bigint | number,
  c: 1n | 2,
  t: T,
  u: U,
  v: V,
): void {
  const plus = [+a, +b, +c, +t, +u, +v, +1n, +-1n];
  const minusBig: null = -a;
  const minusBoth: null = -b;
  const minusLiterals: null = -c;
  const minusParameter: null = -t;
  const minusEither: null = -u;
  const minusNumber: null = -v;
  const invertedBig: null = ~a;
  const invertedBoth: null = ~b;
  const invertedParameter: null = ~t;
  const invertedEither: null = ~u;
  const invertedOne: null = ~1n;
  const twice: null = - -1n;
  void [plus, minusBig, minusBoth, minusLiterals, minusParameter, minusEither, minusNumber];
  void [invertedBig, invertedBoth, invertedParameter, invertedEither, invertedOne, twice];
}

function mixed(a: bigint, n: number, one: 1n): void {
  void [a * 2, 1n - 1, a & 1, a >>> 1n, one * 2, 2 ** a, a / n, n % 1n, a + 1, 1 + one];
  let x = a;
  x **= 2;
  x += 1;
  x >>>= 1n;
  x -= 1n;
  void x;
}

function same(a: bigint, one: 1n): void {
  const product: null = one * 2n;
  const sum: null = one + 2n;
  const shifted: null = a << 1n;
  void [product, sum, shifted];
}

function steps(a: bigint, b: bigint | number): void {
  let big = a;
  let both = b;
  const before: null = big++;
  const after: null = --both;
  void [before, after];
}

function compared(a: bigint, one: 1n, two: 2n, n: number): void {
  void [a < n, one < 2, a === n, one === two, one === 1, one == 1, a === 1n];
}
void [unary, mixed, same, steps, compared];
