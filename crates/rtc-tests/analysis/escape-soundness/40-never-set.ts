// A variable of a module that a function sets holds that function only if the program runs who sets it.
interface Box {
  n: number;
}
type Tell = (box: Box) => void;

const kept: Box[] = [];
let never: Tell | undefined;
let always: Tell | undefined;

function keep(box: Box): void {
  kept.push(box);
}

function keepToo(box: Box): void {
  kept.push(box);
}

// Nothing calls it.
export function observe(): void {
  never = keep;
}

function follow(): void {
  always = keepToo;
}

// The server calls it for each request.
export function fetch(): number {
  follow();
  const one = { n: 1 };
  const two = { n: 2 };
  never?.(one);
  always?.(two);
  return one.n + two.n;
}
