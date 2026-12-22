// milestone: M1
// An entry goes with its key, and the callback of a registry runs on the core after the sweep.
class Node {
  readonly links: number[];
  constructor(size: number) {
    this.links = Array.from({ length: size }, (_, i) => i);
  }
}
const seen: string[] = [];
const registry = new FinalizationRegistry<string>((name) => {
  seen.push(name);
});
const notes = new WeakMap<Node, string>();
const kept = new Node(4);
notes.set(kept, "kept");
function drop(): WeakRef<Node> {
  const lost = new Node(1000);
  notes.set(lost, "lost");
  registry.register(lost, "lost");
  registry.register(kept, "kept");
  console.log(notes.get(lost), notes.has(lost));
  return new WeakRef(lost);
}
const lost = drop();
const held = new WeakRef(kept);
// Memory that lives for a while, so that a full collection comes.
let pile: Node[] = [];
for (let turn = 0; turn < 5000 && seen.length === 0; turn++) {
  if (turn % 100 === 0) pile = [];
  for (let i = 0; i < 100; i++) pile.push(new Node(1000));
  await new Promise<void>((resolve) => setTimeout(resolve, 0));
}
console.log(pile.length > 0, seen.join(), lost.deref() === undefined, held.deref() === kept, notes.get(kept));
