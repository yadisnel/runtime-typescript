// A place that a call changes, read where any value that its declaration allows is taken: the read gives the value that
// the place holds now, whatever a condition or an assignment said of it.
type Held = { name: string };
class Box {
  item: Held | string | undefined = undefined;
  fill(value: Held | string | undefined): void {
    this.item = value;
  }
  now(): Held | string | undefined {
    this.item = undefined;
    this.fill({ name: "box" });
    return this.item;
  }
  given(): string {
    this.item = undefined;
    this.fill("given");
    return shown(this.item);
  }
  part(): { value: Held | string | undefined } {
    this.item = undefined;
    this.fill("part");
    return { value: this.item };
  }
}

function shown(value: Held | string | undefined): string {
  if (value === undefined) {
    return "nothing";
  }
  return typeof value === "string" ? value : value.name;
}

function closed(): string {
  let kept: string | undefined;
  const keep = (): void => {
    kept = "a";
  };
  kept = undefined;
  keep();
  return String(kept);
}

function written(): string {
  let kept: number | string | undefined = undefined;
  const keep = (value: number | string): void => {
    kept = value;
  };
  keep(2.5);
  const first = `${kept}`;
  keep("text");
  return `${first},${kept}`;
}

async function found(): Promise<Held | "taken" | "ended"> {
  let out: Held | "taken" | "ended" = "taken";
  await Promise.resolve().then(() => {
    out = { name: "found" };
  });
  return out;
}

function after(): string {
  let kept: string | undefined = undefined;
  const keep = (value: string | undefined): void => {
    kept = value;
  };
  keep("after");
  const said = shown(kept);
  keep(undefined);
  return `${said},${shown(kept)}`;
}

export async function run(): Promise<string> {
  const box = new Box();
  const parts = [shown(box.now()), box.given(), shown(box.part().value), closed(), written()];
  return [...parts, shown(await found()), after()].join(" ");
}
