// Taken apart by a pattern, spread or put together again: the parts keep living as long as what gets them.
interface Pair {
  left: { n: number };
  right: { n: number };
}
let kept: { n: number } | undefined;
const all: { n: number }[] = [];
// The server calls it for each request.
export function fetch(): number {
  const pair: Pair = { left: { n: 1 }, right: { n: 2 } };
  const { left, ...rest } = pair;
  const [first] = [{ n: 3 }];
  const copy = { ...pair };
  all.push(...[{ n: 4 }]);
  let target = { n: 5 };
  [target] = [{ n: 6 }];
  kept = target;
  return left.n + rest.right.n + (first === undefined ? 0 : first.n) + copy.left.n + kept.n;
}
