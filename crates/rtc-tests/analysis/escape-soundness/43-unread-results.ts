// What a function that is called gives to nobody joins nothing with what its other calls give, and an argument that holds
// nothing joins nothing with the ones in its place. A promise that nobody reads still keeps what it needs on the heap, and
// so does a function that keeps what it gets or gives.
interface Box {
  n: number;
}
const kept: Box[] = [];

declare function pause(ms: number): Promise<void>;

function run(step: () => unknown): void {
  step();
}

function give(step: (first: Box | undefined, second: Box) => unknown, second: Box): void {
  step(undefined, second);
}

function each(step: (value: Box) => Box, value: Box): number {
  step(value);
  return step(value).n;
}

function late(): void {
  const waited = { n: 1 };
  run(async () => {
    await pause(1);
    waited.n += 1;
  });
}

function stored(): void {
  const given = { n: 2 };
  run(() => {
    kept.push(given);
    return given;
  });
}

function second(): void {
  give((_first, box) => kept.push(box), { n: 3 });
}

function local(): number {
  const own = { n: 4 };
  run(() => own);
  give((first, box) => first ?? box, own);
  return own.n + each((box) => ({ n: box.n + 1 }), own);
}

// The server calls it for each request.
export function fetch(): number {
  late();
  stored();
  second();
  return local();
}
