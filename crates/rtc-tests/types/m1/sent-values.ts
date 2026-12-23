// The context of a generator expression says what its caller sends, which is the value of its `yield` (007 T006).

type Steps = () => Generator<string, string, string[]> | string;
const lacking: Steps = function* () {
  const next = yield "";
  return next[0];
};
const steps: Steps = function* () {
  const next = yield "";
  return next.join(",");
};
const wrong: Steps = function* () {
  const next: number = yield "";
  return next.toFixed(0);
};
type AsyncSteps = () => AsyncGenerator<string, string, string[]> | string;
const later: AsyncSteps = async function* () {
  const next = yield "";
  return next.join(",");
};
const laterLacking: AsyncSteps = async function* () {
  const next = yield "";
  return next[0];
};
const untyped = function* () {
  const next = yield "";
  void next;
};

void [lacking, steps, wrong, later, laterLacking, untyped];

// Without that context, the place of each `yield` says it.
const asking = function* () {
  const count: number = yield 1;
  return count;
};
const running = asking();
running.next(2);
running.next("two");
const twice = function* () {
  const first: number | string = yield 1;
  const second: number | boolean = yield 2;
  void [first, second];
};
twice().next(1);
twice().next("one");
const unasked = function* () {
  yield 1;
};
unasked().next("any");
