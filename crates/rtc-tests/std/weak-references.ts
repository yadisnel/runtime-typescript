// What a collection takes: the entries of the keys that died, what a `WeakRef` had, and the calls of a registry. The core
// collects while it waits for the promise of `run`.
class Node {
  readonly links: number[];
  constructor(readonly id: number) {
    this.links = Array.from({ length: 10 }, (_, i) => i + id);
  }
}

const COUNT = 50;
/** A word of the stack may still have the address of one or two. */
const ENOUGH = 40;

class Told {
  readonly names: string[] = [];
  #enough: () => void = () => {};
  readonly enough: Promise<void> = new Promise<void>((resolve) => {
    this.#enough = resolve;
  });

  add(name: string): void {
    this.names.push(name);
    if (this.names.length === ENOUGH) {
      this.#enough();
    }
  }
}

// A registry that nothing reaches calls nothing, and only its callback has the promise that `run` waits for.
const told = new Told();
let failures = 0;
const registry = new FinalizationRegistry<string>((name) => {
  told.add(name);
  if (name === "lost 7") {
    failures += 1;
    throw new Error("the others get their call");
  }
});

/** Makes nodes that only the weak references have. The value of each entry has its key. */
function lose(notes: WeakMap<Node, Node[]>, out: Token): WeakRef<Node>[] {
  const refs: WeakRef<Node>[] = [];
  for (let i = 0; i < COUNT; i++) {
    const node = new Node(i);
    notes.set(node, [node]);
    registry.register(node, `lost ${i}`);
    registry.register(node, "taken out", out);
    refs.push(new WeakRef(node));
  }
  return refs;
}

interface Token {
  readonly name: string;
}

export async function run(): Promise<string> {
  const notes = new WeakMap<Node, Node[]>();
  const kept = new Node(1000);
  notes.set(kept, [kept, new Node(1001)]);
  registry.register(kept, "kept");
  const token: Token = { name: "token" };
  const refs = lose(notes, token);
  const alive = refs.filter((ref) => ref.deref() !== undefined).length;
  const taken = registry.unregister(token);
  const held = new WeakRef(kept);
  await told.enough;
  const dead = refs.filter((ref) => ref.deref() === undefined).length;
  const names = new Set(told.names);
  const values = notes.get(kept)?.map((node) => node.id + node.links[9]!);
  return [
    alive,
    taken,
    dead >= ENOUGH,
    names.size === told.names.length,
    names.has("kept") || names.has("taken out"),
    failures <= 1,
    held.deref() === kept,
    values?.join(" "),
  ].join();
}
