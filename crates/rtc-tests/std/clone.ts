// `structuredClone`: the copy shares nothing that can change with the original.
const KEY: unique symbol = Symbol("s");

interface Node {
  name: string;
  next: Node | null;
  tags?: string[];
}

interface Mixed {
  id: number | string | boolean | bigint | null;
  at?: number;
  of: (number | string)[];
  pair: [string, Node];
}

const lines: string[] = [];

function say(what: string, value: unknown): void {
  lines.push(`${what}: ${String(value)}`);
}

function plain(): void {
  say("number", structuredClone(4.5));
  say("text", structuredClone("día"));
  say("undefined", structuredClone(undefined));
  say("null", structuredClone(null));
  say("bigint", structuredClone(123456789012345678901234567890n) + 1n);
  const list = [1, 2, 3];
  const copy = structuredClone(list);
  copy.push(4);
  list[0] = 9;
  say("arrays", `${list.join()} ${copy.join()}`);
  const texts = structuredClone(["a", "b"]);
  texts.push("c");
  say("texts", texts.join());
  say("empty", structuredClone<number[]>([]).length);
}

function objects(): void {
  const last: Node = { name: "last", next: null };
  const mixed: Mixed = { id: 7, of: [1, "two", 3], pair: ["x", last] };
  const copy = structuredClone(mixed);
  copy.pair[1].name = "changed";
  copy.of[1] = 2;
  say("original", JSON.stringify(mixed));
  say("copy", JSON.stringify(copy));
  for (const id of ["text", true, null, 2n ** 80n]) {
    say("union", structuredClone<Mixed>({ ...mixed, id, at: 3 }).id);
  }
  const frozen = Object.freeze({ a: 1 });
  say("frozen", Object.isFrozen(structuredClone(frozen)));
  const parsed: unknown = JSON.parse('{"b":[1,{"c":null}],"a":"text"}');
  say("parsed", JSON.stringify(structuredClone(parsed)));
}

function cycles(): void {
  const first: Node = { name: "first", next: null, tags: ["t"] };
  const second: Node = { name: "second", next: first };
  first.next = second;
  const copy = structuredClone(first);
  say("cycle", copy.next?.next === copy && copy !== first && copy.next !== second);
  const shared = structuredClone([first, first]);
  say("shared", shared[0] === shared[1] && shared[0] !== first);
  let long: Node = { name: "0", next: null };
  for (let i = 1; i < 1_000; i += 1) {
    long = { name: String(i), next: long };
  }
  let count = 0;
  for (let node: Node | null = structuredClone(long); node !== null; node = node.next) {
    count += 1;
  }
  say("long", count);
}

/** Looks for the keys of a copied map, takes some out and adds others. */
function keyed(count: number): void {
  const map = new Map<Node, number>();
  const nodes: Node[] = [];
  for (let i = 0; i < count; i += 1) {
    const node: Node = { name: `n${i}`, next: null };
    nodes.push(node);
    map.set(node, i);
  }
  const [copy, keys] = structuredClone<[Map<Node, number>, Node[]]>([map, nodes]);
  say(`map ${count} found`, keys.every((key, i) => copy.get(key) === i));
  say(`map ${count} apart`, nodes.some((node) => copy.has(node)));
  keys.forEach((key, i) => {
    if (i % 3 !== 0) {
      copy.delete(key);
    }
  });
  const added: Node = { name: "added", next: null };
  copy.set(added, -1);
  say(`map ${count} size`, `${copy.size} ${copy.get(added)} ${map.size}`);
  say(`map ${count} order`, [...copy.keys()].slice(0, 3).map((key) => key.name).join());
  const set = structuredClone(new Set(nodes));
  const [one] = set;
  say(`set ${count}`, `${set.size} ${one !== undefined && set.has(one) && set.delete(one)} ${set.size}`);
}

interface Tree {
  children: Map<Tree, Set<Tree>>;
}

function inside(): void {
  const tree: Tree = { children: new Map<Tree, Set<Tree>>() };
  tree.children.set(tree, new Set([tree]));
  const copy = structuredClone(tree);
  say("map with itself", copy.children.has(copy) && !copy.children.has(tree));
  say("set with it", copy.children.get(copy)?.has(copy));
  const texts = structuredClone(new Map([["a", 1], ["b", 2]]));
  say("map of texts", `${texts.get("a")} ${texts.get("b")} ${texts.has("c")}`);
}

function builtIn(): void {
  const date = new Date(86_400_000);
  const same = structuredClone(date);
  date.setTime(0);
  say("date", same.toISOString());
  const bytes = new Uint8Array([1, 2, 3, 4]);
  const views = structuredClone<[Uint8Array, DataView]>([bytes, new DataView(bytes.buffer)]);
  bytes[0] = 9;
  views[0][1] = 7;
  say("bytes", `${views[0].join()} ${views[1].getUint8(1)} ${bytes.join()}`);
  const error = structuredClone(new RangeError("too far"));
  say("error", `${error instanceof RangeError} ${error.name} ${error.message} ${"cause" in error}`);
  const reason = { why: "far" };
  const caused = structuredClone(new Error("caused", { cause: reason }));
  say("cause", `${JSON.stringify(caused.cause)} ${caused.cause === reason}`);
}

function refused(what: string, clone: () => unknown): void {
  try {
    clone();
    say(what, "copied");
  } catch {
    say(what, "refused");
  }
}

export function run(): string {
  plain();
  objects();
  cycles();
  keyed(5);
  keyed(100);
  inside();
  builtIn();
  refused("function", () => structuredClone(() => 1));
  refused("method", () => structuredClone({ call: (): number => 1 }));
  refused("symbol", () => structuredClone([KEY]));
  refused("promise", () => structuredClone(Promise.resolve(1)));
  refused("empty weak map", () => structuredClone(new WeakMap<object, number>()));
  refused("empty weak set", () => structuredClone(new WeakSet<object>()));
  refused("weak map", () => structuredClone(new WeakMap<object, number>([[{}, 1]])));
  return lines.join("\n");
}
