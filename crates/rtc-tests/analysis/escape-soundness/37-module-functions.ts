// A binding of a module that only gets functions written there runs one of those. One that gets any other value may run
// anything.
interface Box {
  n: number;
}
const kept: Box[] = [];
const others: ((box: Box) => number)[] = [(box) => kept.push(box)];

let read: (box: Box) => number;
let keep: (box: Box) => number = (box) => box.n;
let any: (box: Box) => number = (box) => box.n;

class Reads {
  static {
    read = (box) => box.n;
    keep = (box) => kept.push(box);
  }
}

function change(): void {
  for (const other of others) {
    any = other;
  }
}

// The server calls it for each request.
export function fetch(): number {
  change();
  const one = { n: 1 };
  const two = { n: 2 };
  const three = { n: 3 };
  return read(one) + keep(two) + any(three) + (new Reads() instanceof Reads ? 1 : 0);
}
