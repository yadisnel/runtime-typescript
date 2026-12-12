interface Box<T> {
  value: T;
}
interface Box<U> {
  other: U;
}
interface Same<T extends string> {
  value: T;
}
interface Same<T extends string> {
  other: T;
}

function jumps(count: number): number {
  let total = 0;
  outer: while (count > 0) {
    class Runner {
      static {
        if (count === 1) {
          break outer;
        }
        if (count === 2) {
          continue;
        }
        inner: for (let i = 0; i < 2; i++) {
          if (i === 1) {
            continue inner;
          }
          break;
        }
        switch (count) {
          case 3:
            break;
        }
      }
    }
    total += 1;
    count -= 1;
  }
  return total;
}

export type { Box, Same };
export { jumps };
