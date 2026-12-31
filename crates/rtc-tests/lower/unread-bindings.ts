// A variable of a module that nothing reads: what is assigned to it still runs, and the assignment still has its value.
// One whose new value comes from the old one is read.
interface Box {
  n: number;
}

let calls = 0;
let unread: Box | null = null;
let late: Box | null = null;
let first = made(1);
let asked: Box | null = null;
let count = 0;

function made(n: number): Box {
  calls += 1;
  return { n };
}

function next(): number {
  return count++;
}

export function run(): string {
  const given = (unread = made(3));
  [late] = [made(4)];
  first = made(5);
  asked = made(6);
  return `${given.n} ${calls} ${next()} ${next()} ${next()} ${typeof asked}`;
}
