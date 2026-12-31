// What a narrowing says of an object that forgot the type of a property: the property is used when it holds the kind of
// value that the narrowed type says, and else the use throws.
// @requests: 3
type Named = { name: string };
type Counted = { count: number };
type Inner = { x: number };
type Held = { data: Inner };
type Maybe = { name: string; count?: number };
type MaybeHeld = { name: string; data?: Inner };
type TagA = { tag: "a"; size: number };
type TagB = { tag?: "b"; name: string };

function attempt(name: string, action: () => unknown): string {
  try {
    return `${name} ${String(action())}`;
  } catch (error) {
    return `${name} ${error instanceof TypeError ? "TypeError" : "another error"}`;
  }
}

function isCounted(value: Named | Counted): value is Counted {
  return "count" in value;
}

function mustHold(value: Named | Held): asserts value is Held {
  if (!("data" in value)) {
    throw new Error("no data");
  }
}

function asserted(value: Named | Held): number {
  mustHold(value);
  return value.data.x;
}

function written(value: Named | Counted): number {
  if ("count" in value) {
    value.count = 7;
    return value.count;
  }
  return -1;
}

function added(value: Named | Counted): number {
  if ("count" in value) {
    value.count += 7;
    return value.count;
  }
  return -1;
}

function given({ count }: Counted): number {
  return count;
}

function passed(value: Named | Counted): number {
  return "count" in value ? given(value) : -1;
}

export function run(): string {
  const real = { name: "a long enough name", count: `x${String(1)}` };
  const holder = { name: "a long enough name", data: { y: `y${String(1)}`, z: 1 } };
  const tagged: { tag: "a"; size: string; name: string } = { tag: "a", size: `s${String(1)}`, name: "n" };
  const hidden: Named = real;
  const held: Named = holder;
  const wide: Named = tagged;
  const other = { name: "right", count: 2 };
  const right: Named = other;
  const read = (value: Named | Counted) => "count" in value ? value.count : -1;
  const deep = (value: Named | Held) => "data" in value ? value.data.x : -1;
  const optional = (value: Maybe) => "count" in value ? value.count : -1;
  const chained = (value: MaybeHeld) => value.data?.x;
  const cast = (value: Named | Held) => (value as Held).data.x;
  const guarded = (value: Named | Counted) => isCounted(value) ? value.count : -1;
  const tag = (value: TagA | TagB) => value.tag === "a" ? value.size : -1;
  return [
    attempt("in", () => read(hidden)),
    attempt("in-write", () => written(hidden)),
    attempt("in-add", () => added(hidden)),
    attempt("in-pass", () => passed(hidden)),
    attempt("in-nested", () => deep(held)),
    attempt("in-optional", () => optional(hidden)),
    attempt("optional", () => chained(held)),
    attempt("as", () => cast(held)),
    attempt("is", () => guarded(hidden)),
    attempt("asserts", () => asserted(held)),
    attempt("tag", () => tag(wide)),
    attempt("right", () => read(right)),
    `${real.name} ${real.count} ${holder.data.y} ${tagged.size}`,
  ].join("\n");
}
