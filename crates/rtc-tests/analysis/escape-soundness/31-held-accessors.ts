// The read of an accessor runs the getters of the object and none of the functions that it holds, and a call runs no
// accessor. What a getter or a setter keeps lives as long as the core, whoever reads it.
interface Box {
  n: number;
}
interface Sized {
  readonly extent: number;
}
interface Last {
  last: Box;
}
const kept: Box[] = [];

function extentOf(sized: Sized): number {
  return sized.extent;
}

function quiet(): number {
  const box = { n: 1 };
  const held = {
    get extent() {
      return 1;
    },
    later: async () => {
      await Promise.resolve();
      return box.n;
    },
  };
  return held.extent + extentOf(held);
}

function called(): number {
  const box = { n: 2 };
  const held = {
    get extent() {
      kept.push(box);
      return 1;
    },
    one: () => 1,
  };
  return held.one();
}

function run(): number {
  const box = { n: 3 };
  const held = {
    get extent() {
      return 1;
    },
    keep: () => {
      kept.push(box);
    },
  };
  held.keep();
  return held.extent;
}

function read(): number {
  const box = { n: 4 };
  const held = {
    get extent() {
      kept.push(box);
      return 1;
    },
  };
  return extentOf(held);
}

function copied(): number {
  const box = { n: 5 };
  const held = {
    get extent() {
      kept.push(box);
      return 1;
    },
  };
  const copy = { ...held };
  return copy.extent;
}

function set(to: Last, box: Box): void {
  to.last = box;
}

function assigned(): number {
  const held = {
    get last(): Box {
      return { n: 0 };
    },
    set last(box: Box) {
      kept.push(box);
    },
  };
  set(held, { n: 6 });
  return held.last.n;
}

function given(): void {
  const held = {
    get push(): (box: Box) => void {
      return (box) => {
        kept.push(box);
      };
    },
  };
  held.push({ n: 7 });
}

// The server calls it for each request.
export function fetch(): number {
  given();
  return quiet() + called() + run() + read() + copied() + assigned();
}
