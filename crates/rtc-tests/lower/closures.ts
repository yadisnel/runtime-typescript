function twice(x: number): number {
  return x * 2;
}

function apply(f: (x: number) => number, x: number): number {
  return f(x);
}

function counter(start: number): () => number {
  let current = start;
  return () => ++current;
}

function perIteration(): string {
  let first: (() => number) | null = null;
  let second: (() => number) | null = null;
  for (let i = 0; i < 2; i++) {
    let own = i * 10;
    const read = () => i + own;
    own += 1;
    if (first === null) {
      first = read;
    } else {
      second = read;
    }
  }
  return `${first === null ? -1 : first()} ${second === null ? -1 : second()}`;
}

function bumped(): string {
  let calls: (() => number) | null = null;
  for (let i = 0; i < 3; i++) {
    if (calls === null) {
      calls = () => i;
    }
    i++;
  }
  return `${calls === null ? -1 : calls()}`;
}

function hoisted(n: number): string {
  return even(n) + label();

  function even(k: number): string {
    return k === 0 ? "even" : odd(k - 1);
  }
  function odd(k: number): string {
    return k === 0 ? "odd" : even(k - 1);
  }
  function label(): string {
    return "!" + n;
  }
}

function expressions(n: number): string {
  const plain = function (x: number): number {
    return x + n;
  };
  const named = function down(k: number): string {
    return "down" + k * n;
  };
  const outer = () => () => n;
  return `${plain(1)} ${named(3)} ${outer()()}`;
}

export function run(): string {
  const add = 5;
  const next = counter(1);
  const nested = (a: number) => (b: number) => a * 100 + b * 10 + add;
  return (
    `${apply(twice, 4)} ${apply((x) => x + add, 4)} ${next()}${next()} ${nested(1)(2)} ` +
    `${perIteration()} ${bumped()} ${hoisted(3)} ${expressions(7)}`
  );
}
