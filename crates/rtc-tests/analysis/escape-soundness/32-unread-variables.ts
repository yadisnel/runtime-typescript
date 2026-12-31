// A variable of a module that no code of the program reads keeps nothing, so what it gets stays in the request. One that
// something reads, or whose old value makes the new one, keeps what it gets, and so does one that another module may read.
interface Box {
  n: number;
}

let unread: Box | null = null;
let forgotten: Box | null = null;
let read: Box | null = null;
let total: Box = { n: 0 };
export let shown: Box | null = null;

// No code of the program calls it, so nothing reads the variable.
export function reader(): Box | null {
  return forgotten;
}

function last(): number {
  return read?.n ?? 0;
}

function set(value: Box): number {
  const given = (unread = value);
  return given.n;
}

function keep(): number {
  const before = last();
  read = { n: 1 };
  shown = { n: 2 };
  forgotten = { n: 3 };
  total ??= { n: 4 };
  return before;
}

// The server calls it for each request.
export function fetch(): number {
  return set({ n: 5 }) + keep();
}
