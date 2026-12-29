// Loops whose variables are integers, and those that leave them at some turn.

function shown(value: number): string {
  return Object.is(value, -0) ? "-0" : String(value);
}

function sums(list: readonly number[]): string {
  let up = 0;
  let down = 0;
  let places = 0;
  for (let i = 0; i < list.length; i += 1) {
    up += list[i] ?? 0;
    places += i * i;
  }
  for (let i = list.length - 1; i >= 0; i -= 1) {
    down -= list[i] ?? 0;
  }
  return `${shown(up)} ${shown(down)} ${shown(places)}`;
}

function halves(limit: number): string {
  const out: string[] = [];
  for (let i = 0; i < limit; i += 1) {
    out.push(shown(i / 2), shown(-i), shown(i * -1), shown((i - 2) % 2));
  }
  return out.join();
}

function beyond(): string {
  let last = 9007199254740990;
  let turns = 0;
  // The number after 2^53 does not exist: the sum stays there.
  while (turns < 5) {
    last += 1;
    turns += 1;
  }
  let product = 1;
  for (let i = 1; i <= 25; i += 1) {
    product *= i;
  }
  let power = 1;
  for (let i = 0; i < 1100; i += 1) {
    power *= 2;
  }
  return `${shown(last)} ${shown(product)} ${shown(power)}`;
}

function changed(limit: number): string {
  const seen: number[] = [];
  for (let i = 0; i < limit; i += 1) {
    seen.push(i);
    if (i === 3) {
      i += 2;
    } else if (i > 7) {
      i *= 1.5;
    }
  }
  return seen.join();
}

function nested(rows: number, columns: number): string {
  let sum = 0;
  let crossed = 0;
  outer: for (let row = 0; row < rows; row += 1) {
    for (let column = 0; column < columns; column += 1) {
      if ((row * column) % 7 === 6) {
        continue outer;
      }
      if (row + column > 12) {
        crossed += 1;
        break;
      }
      sum += row * columns + column;
    }
  }
  return `${sum} ${crossed}`;
}

function kept(count: number): string {
  const readers: (() => number)[] = [];
  let total = 0;
  for (let i = 0; i < count; i += 1) {
    readers.push(() => i * 10 + total);
    total += i;
  }
  return readers.map((read) => read()).join();
}

function reversed(from: number): string {
  let digits = 0;
  let rest = from;
  while (rest > 0) {
    digits = digits * 10 + (rest % 10);
    rest = Math.floor(rest / 10);
  }
  return shown(digits);
}

function divisor(first: number, second: number): string {
  let [a, b] = [first, second];
  while (b !== 0) {
    [a, b] = [b, a % b];
  }
  return shown(a);
}

export function run(): string {
  return [
    sums([1, 2, 3]),
    sums([]),
    sums([0.1, 0.2, 0.3]),
    sums([-0, -0]),
    halves(5),
    beyond(),
    changed(30),
    nested(9, 9),
    kept(4),
    reversed(9876543210),
    reversed(1.5),
    divisor(48, -18),
    divisor(-48, 18),
    divisor(7.5, 2.5),
  ].join("\n");
}

console.log(run());
