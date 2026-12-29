class Node2 {
  constructor(public name: string, public parent?: Node2, readonly depth?: number) {}
  clear(): void { this.parent = undefined; }
}
const alone = new Node2("a");
const above: Node2 | undefined = alone.parent;
const never: Node2 = alone.parent;
const shape: { parent?: Node2 } = alone;
const wide: { parent?: Node2 | undefined } = alone;
alone.depth = 1;
