// Types that name themselves in a signature, in an array, in a tuple and in a union.
interface Lazy {
  (): Lazy;
}
interface Step {
  (n: number): Step | undefined;
}
type Nested = Nested[];
type Chain = [number, Chain | undefined];
interface Ping {
  (n: number): Pong;
}
interface Pong {
  (n: number): Ping;
}
interface Visitor {
  (next: Visitor, n: number): number;
}
let calls = 0;
function lazy(): Lazy {
  calls += 1;
  return () => lazy();
}
function step(n: number): Step {
  calls += n;
  return (m) => (m > 2 ? undefined : step(m));
}
function depth(value: Nested): number {
  let most = 0;
  for (const inner of value) {
    const inside = depth(inner);
    if (inside > most) {
      most = inside;
    }
  }
  return most + 1;
}
function total(chain: Chain): number {
  const rest = chain[1];
  return rest === undefined ? chain[0] : chain[0] + total(rest);
}
function ping(n: number): Pong {
  calls += n;
  return (m) => {
    calls += m;
    return ping;
  };
}
const visit: Visitor = (next, n) => (n > 3 ? n : next(next, n + 1));
export function run(): string {
  const again = lazy()()();
  const same: Lazy = again();
  same();
  const first = step(1)(2);
  const last = first === undefined ? undefined : first(3);
  const nested: Nested = [[], [[], [[]]]];
  const inner = nested[1]!;
  ping(10)(20)(30);
  return `${calls} ${last === undefined} ${depth(nested)} ${inner.length} ${total([1, [2, [3, undefined]]])} ${visit(visit, 0)}`;
}
