// The value of a place that a call changed, assigned to another place whose type takes it: it goes there as it is, and
// the reads of the new place go by the value.
type Held = { name: string };

function shown(value: Held | string | undefined): string {
  if (value === undefined) {
    return "nothing";
  }
  return typeof value === "string" ? value : value.name;
}

class Box {
  item: Held | string | undefined = undefined;
  readonly #first: Held | string | undefined;
  constructor(fill: (keep: (value: Held | string) => void) => void) {
    let kept: Held | string | undefined = undefined;
    fill((value) => {
      kept = value;
    });
    this.#first = kept;
    this.item = kept;
  }
  first(): string {
    return shown(this.#first);
  }
}

function thrown(body: () => string): string {
  try {
    return body();
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "other";
  }
}

function declared(): string {
  let kept: Held | string | undefined = undefined;
  const keep = (value: Held | string): void => {
    kept = value;
  };
  keep({ name: "declared" });
  const found: Held | string | undefined = kept;
  let other: Held | string | undefined = kept;
  const read = (): string => shown(found);
  const said = `${shown(found)},${shown(other)},${read()}`;
  other = "other";
  return `${said},${other.length}`;
}

function narrowed(): string {
  let kept: Held | undefined = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  const found: Held | undefined = kept;
  return found.name;
}

function property(box: Box): string {
  let kept: Held | undefined = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  box.item = kept;
  return box.item.name;
}

function untyped(): string {
  let kept;
  kept = { name: "first" };
  const drop = (): void => {
    kept = undefined;
  };
  drop();
  const found: Held | undefined = kept;
  const again: Held | undefined = found;
  return again.name;
}

export function run(): string {
  const box = new Box((keep) => {
    keep({ name: "box" });
  });
  const held = [box.first(), shown(box.item), declared()];
  return [...held, thrown(narrowed), thrown(() => property(box)), thrown(untyped)].join(" ");
}
