// A function that another one returns or puts in an object runs where that value is called: what it captures is part of the
// value.
interface Box {
  n: number;
}
const kept: Box[] = [];
const later: ((box: Box) => void)[] = [];

class Page {
  readonly parts: Box[] = [];
}

class Tag {
  readonly write: (to: Page) => void;
  constructor(write: (to: Page) => void) {
    this.write = write;
  }
}

function tag(n: number): Tag {
  const box = { n };
  return new Tag((to) => {
    to.parts.push(box);
  });
}

function around(make: () => Tag): Tag {
  return new Tag((to) => make().write(to));
}

function variable(): [set: (box: Box) => void, get: () => Box] {
  let held: Box = { n: 0 };
  return [(box) => {
    held = box;
  }, () => held];
}

function constant(): () => Box {
  const held = { n: 1 };
  return () => held;
}

function pusher(to: Box[]): (box: Box) => void {
  return (box) => {
    to.push(box);
  };
}

function deep(): () => () => (box: Box) => void {
  return () => () => (box) => {
    kept.push(box);
  };
}

// The server calls it for each request.
export function fetch(): number {
  const page = new Page();
  around(() => tag(1)).write(page);
  const [set, get] = variable();
  set({ n: 2 });
  kept.push(get());
  kept.push(constant()());
  pusher(kept)({ n: 3 });
  pusher([])({ n: 4 });
  later.push(pusher([]));
  deep()()()({ n: 5 });
  return page.parts.length;
}
