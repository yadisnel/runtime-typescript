// An object has a field for each function that may hear of something. What goes to the one that no code gives goes to
// none of the others. A field that a pattern, a literal or a class of its own gives may keep what it gets.
interface Item {
  n: number;
}

const kept: Item[] = [];

function keep(item: Item): void {
  kept.push(item);
}

class Hooks {
  onItem: ((item: Item) => void) | undefined = undefined;
  onEnd: ((item: Item) => void) | undefined;
  onPart: ((item: Item) => void) | undefined = undefined;
  onNone: ((item: Item) => void) | null = null;
}

interface Open {
  onOpen?: ((item: Item) => void) | undefined;
}

class Opened {
  onOpen: ((item: Item) => void) | undefined = undefined;
}

class Given {
  onGiven: ((item: Item) => void) | undefined = keep;
}

class Later {
  onGiven: ((item: Item) => void) | undefined = undefined;
}

function unset(hooks: Hooks, n: number): number {
  hooks.onPart?.({ n });
  hooks.onNone?.({ n });
  return n;
}

function assigned(hooks: Hooks, n: number): number {
  hooks.onItem?.({ n });
  return n;
}

function destructured(hooks: Hooks, n: number): number {
  hooks.onEnd?.({ n });
  return n;
}

function literal(open: Open, n: number): number {
  open.onOpen?.({ n });
  return n;
}

function initialized(given: Given | Later, n: number): number {
  given.onGiven?.({ n });
  return n;
}

// The server calls it for each request.
export function fetch(): number {
  const hooks = new Hooks();
  hooks.onItem = keep;
  [hooks.onEnd] = [keep];
  const opens: Open[] = [new Opened(), { onOpen: keep }];
  let sum = unset(hooks, 1) + assigned(hooks, 2) + destructured(hooks, 3);
  for (const open of opens) {
    sum += literal(open, 4);
  }
  return sum + initialized(new Given(), 5) + initialized(new Later(), 6);
}
