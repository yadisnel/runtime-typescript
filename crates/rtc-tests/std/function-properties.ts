// The properties that a program gives to a function in the scope that declares it.

export function twice(value: number): number {
  twice.calls += 1;
  return value * 2;
}
twice.calls = 0;
twice.LIMIT = 100;
twice.label = "twice";
twice.squared = (value: number): number => value * value;
twice.halved = half;
twice.same = same;

function half(value: number): number {
  return value / 2;
}

function same<T>(value: T): T {
  return value;
}

function reset(): void {
  counter.count = 0;
}

function counter(): number {
  counter.count++;
  return counter.count;
}
counter.count = 5;

const shout = (text: string): string => `${text}${shout.mark}`;
shout.mark = "!";

function early(): string {
  return `${late.ready}`;
}
function late(): string {
  return early();
}
late.ready = [1, 2, 3].map((n) => n + twice.LIMIT);

function inner(start: number): string {
  function step(by: number): number {
    step.total += by;
    return step.total;
  }
  step.total = start;
  step.name$ = `from ${start}`;
  step(1);
  const read = (): string => `${step.name$} ${step.total}`;
  step(10);
  return read();
}

export function run(): string {
  const first = counter();
  reset();
  const second = counter();
  counter.count += 7;
  return [
    twice(4),
    twice(5),
    twice.calls,
    twice.LIMIT,
    twice.label,
    twice.squared(9),
    twice.halved(9),
    twice.same("s"),
    twice.same(3),
    first,
    second,
    counter.count,
    shout("hey"),
    late(),
    inner(3),
    inner(30),
    [1, 2].map(twice).join("+"),
  ].join(" ");
}
