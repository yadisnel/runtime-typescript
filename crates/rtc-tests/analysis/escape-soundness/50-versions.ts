// `filter` and `slice` have two versions: a call whose array ends with the request runs the one that makes it in the
// arena, whatever the others ask. What a call keeps is on the heap, and so is all that goes with it.
interface Item {
  n: number;
}

class Refused extends Error {
  readonly item: Item;
  constructor(item: Item) {
    super("no");
    this.item = item;
  }
}

let kept: Item[] = [];
let seen: Item | undefined;
const failures: unknown[] = [];

function inTheRequest(): number {
  const items: Item[] = [{ n: 1 }, { n: 2 }];
  const some = items.filter((item) => item.n > 1);
  return some.slice(0).length;
}

function keptByAGlobal(): void {
  const items: Item[] = [{ n: 3 }];
  kept = items.filter((item) => item.n > 1).slice(0);
}

function keptByTheCallback(): number {
  const items: Item[] = [{ n: 4 }];
  const some = items.filter((item) => {
    seen = item;
    return true;
  });
  return some.length;
}

function thrownByTheCallback(): number {
  const items: Item[] = [{ n: 5 }];
  const some = items.filter((item) => {
    throw new Refused(item);
  });
  return some.length;
}

function keptWhenCaught(): number {
  try {
    return thrownByTheCallback();
  } catch (error) {
    failures.push(error);
    return failures.length;
  }
}

// The server calls it for each request.
export function fetch(): number {
  keptByAGlobal();
  return inTheRequest() + keptByTheCallback() + keptWhenCaught() + kept.length + (seen?.n ?? 0);
}
