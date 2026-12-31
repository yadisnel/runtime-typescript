// The method of a class that the program never makes does not run, so it keeps nothing of its object. An object with the same
// members may have one that does.
interface Box {
  n: number;
}
const kept: Box[] = [];

class Problem {
  readonly box: Box;
  constructor(box: Box) {
    this.box = box;
  }
  summary(): number {
    return this.box.n;
  }
}

function summed(value: Problem): number {
  return value.summary();
}

// The server calls it for each request.
export function fetch(): number {
  const two = { n: 2 };
  const summary = (): number => kept.push(two);
  return summed({ box: two, summary });
}
