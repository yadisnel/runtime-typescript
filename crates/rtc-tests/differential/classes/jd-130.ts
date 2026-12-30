// divergence: JD-130
class Item {
  constructor(public name: string) {}
}
class Other {
  constructor(public size: number) {}
}
type Shape = { kind: "text"; text: string } | { kind: "size"; size: number };

class Box {
  item: Item | undefined = new Item("item");
  text: string | null = "text";
  either: Item | Other = new Item("either");
  callback: ((n: number) => string) | undefined = (n) => `called ${n}`;
  count: number | undefined = 1;
  key: "item" | "text" = "item";
  mode: "on" | "off" = "off";
  readonly fixed: Item | undefined = new Item("fixed");
  clear(): void {
    this.item = undefined;
    this.text = null;
    this.either = new Other(2.5);
    this.callback = undefined;
    this.count = undefined;
    this.key = "text";
    this.mode = "on";
  }
}

let name: string | undefined = "name";
let value: number | string = 1;
let shape: Shape = { kind: "text", text: "shape" };
let anything: unknown = new Item("anything");
const deep: { a: { b: string | undefined } } = { a: { b: "deep" } };
const holder: { b?: string | undefined } = { b: "holder" };
const list: (string | undefined)[] = ["first", "second"];
const record: Record<"a", Item | undefined> = { a: new Item("record") };

function change(): void {
  name = undefined;
  value = "text";
  shape = { kind: "size", size: 1.5 };
  anything = new Other(3.5);
  deep.a.b = undefined;
  holder.b = undefined;
  list[0] = undefined;
  record["a"] = undefined;
}

function restore(): void {
  name = "name";
  value = 1;
  shape = { kind: "text", text: "shape" };
  anything = new Item("anything");
  deep.a.b = "deep";
  holder.b = "holder";
  list[0] = "first";
  record["a"] = new Item("record");
}

const lines: string[] = [];

function attempt(title: string, body: (box: Box) => unknown): void {
  restore();
  try {
    lines.push(`${title}: ${String(body(new Box()))}`);
  } catch (error) {
    lines.push(`${title}: ${error instanceof Error ? `${error.name} ${error.code}` : "thrown"}`);
  }
}

function properties(): void {
  attempt("property", (box) => {
    if (box.item) {
      box.clear();
      return box.item.name;
    }
    return "";
  });
  attempt("alias", (box) => {
    const same = box;
    if (box.item) {
      same.item = undefined;
      return box.item.name;
    }
    return "";
  });
  attempt("class of a union", (box) => {
    if (box.either instanceof Item) {
      box.clear();
      return box.either.name.toUpperCase();
    }
    return "";
  });
  attempt("nested", () => {
    if (deep.a.b !== undefined) {
      change();
      return deep.a.b.toUpperCase();
    }
    return "";
  });
  attempt("optional", () => {
    if (holder.b !== undefined) {
      change();
      return holder.b.toUpperCase();
    }
    return "";
  });
  attempt("assigned", (box) => {
    box.text = null;
    box.text = "long";
    box.clear();
    return box.text.length;
  });
  attempt("callback", (box) => {
    if (box.callback) {
      box.clear();
      return box.callback(1);
    }
    return "";
  });
  attempt("compound", (box) => {
    if (box.count !== undefined) {
      box.clear();
      box.count += 1;
      return box.count;
    }
    return "";
  });
  attempt("update", (box) => {
    if (box.count !== undefined) {
      box.clear();
      box.count++;
      return box.count;
    }
    return "";
  });
  attempt("pattern", (box) => {
    if (box.item && box.text !== null) {
      box.clear();
      const { item, text } = box;
      return item.name + text.length;
    }
    return "";
  });
  attempt("chain", (box) => {
    const maybe: Box | undefined = lines.length >= 0 ? box : undefined;
    if (maybe?.item) {
      box.clear();
      return maybe.item.name;
    }
    return "";
  });
}

function variables(): void {
  attempt("variable", () => {
    if (name) {
      change();
      return name.length;
    }
    return "";
  });
  attempt("captured", () => {
    let held: string | undefined = "held";
    const drop = (): void => {
      held = undefined;
    };
    if (held !== undefined) {
      drop();
      return held.length;
    }
    return "";
  });
  attempt("number", () => {
    if (typeof value === "number") {
      change();
      return value + 1;
    }
    return "";
  });
  attempt("union", () => {
    if (shape.kind === "text") {
      change();
      return shape.text.toUpperCase();
    }
    return "";
  });
  attempt("unknown", () => {
    if (anything instanceof Item) {
      change();
      return anything.name.toUpperCase();
    }
    return "";
  });
  attempt("element", () => {
    if (list[0] !== undefined) {
      change();
      return list[0].length;
    }
    return "";
  });
  attempt("record", () => {
    if (record["a"]) {
      change();
      return record["a"].name;
    }
    return "";
  });
  attempt("loop", () => {
    if (name) {
      let total = 0;
      for (let i = 0; i < 2; i++) {
        total += name.length;
        change();
      }
      return total;
    }
    return "";
  });
}

function changeNumber(box: { held: string | number }): void {
  box.held = "text";
}

function changeText(box: { held: string | number }): void {
  box.held = 7.5;
}

function assignments(): void {
  attempt("assigned number", () => {
    let held: string | number = 1;
    const store = (): void => {
      held = "text";
    };
    store();
    return held + 1;
  });
  attempt("assigned text", () => {
    let held: string | number = "text";
    const store = (): void => {
      held = 7.5;
    };
    store();
    return held.length;
  });
  attempt("argument number", () => {
    const box: { held: string | number } = { held: 1 };
    if (typeof box.held === "number") {
      changeNumber(box);
      return box.held + 1;
    }
    return "";
  });
  attempt("argument text", () => {
    const box: { held: string | number } = { held: "text" };
    if (typeof box.held === "string") {
      changeText(box);
      return box.held.length;
    }
    return "";
  });
}

function templates(): void {
  attempt("part of primitives", () => {
    let held: string | number = "text";
    const store = (): void => {
      held = 7.5;
    };
    store();
    return `${held}`;
  });
  attempt("part of unknown", () => {
    let held: unknown = 1;
    const store = (): void => {
      held = 7.5;
    };
    if (typeof held === "number") {
      held = "text";
    }
    if (typeof held === "string") {
      store();
      return `${held}`;
    }
    return "";
  });
  attempt("part of an object", () => {
    let held: string | Item = "text";
    const store = (): void => {
      held = new Item("stored");
    };
    store();
    return `${held}`;
  });
}

function fail(): void {
  throw new Error("fail");
}

function interrupted(): void {
  attempt("inner try", () => {
    let held: string | number = 1;
    try {
      try {
        held = "text";
        fail();
        held = 2;
      } catch {
        fail();
        held = 3;
      }
    } catch {
      return held + 1;
    }
    return "";
  });
  attempt("inner catch", () => {
    let held: string | number = "text";
    try {
      try {
        fail();
      } catch {
        held = 7.5;
        fail();
        held = "again";
      }
    } catch {
      return held.length;
    }
    return "";
  });
  attempt("called there", () => {
    let held: string | number = "text";
    try {
      (() => {
        held = 7.5;
        fail();
        held = "again";
      })();
    } catch {
      return held.length;
    }
    return "";
  });
}

function says(mode: "off"): string {
  switch (mode) {
    case "off":
      return "it is off";
  }
}

function literals(): void {
  attempt("key", (box) => {
    if (box.key === "item") {
      box.clear();
      const key = box.key;
      return typeof box[key];
    }
    return "";
  });
  attempt("literal", (box) => {
    if (box.mode === "off") {
      box.clear();
      return box.mode;
    }
    return "";
  });
  attempt("every case", (box) => {
    if (box.mode === "off") {
      box.clear();
      return says(box.mode);
    }
    return "";
  });
}

function sure(): void {
  attempt("only tested", (box) => {
    box.text = null;
    box.clear();
    box.text = null;
    box.item = undefined;
    const fill = (): void => {
      box.text = "filled";
    };
    fill();
    return box.text !== null ? "changed" : "null";
  });
  attempt("read only", (box) => {
    if (box.fixed) {
      box.clear();
      return box.fixed.name;
    }
    return "";
  });
  attempt("same value", (box) => {
    if (box.item) {
      attempt("inside", () => "nothing");
      return box.item.name;
    }
    return "";
  });
  attempt("asked again", (box) => {
    if (box.item) {
      box.clear();
      if (box.item) {
        return box.item.name;
      }
      return "gone";
    }
    return "";
  });
}

async function waits(): Promise<void> {
  const box = new Box();
  try {
    if (box.item) {
      const later = Promise.resolve().then(() => box.clear());
      await later;
      lines.push(box.item.name);
    }
  } catch (error) {
    lines.push(`wait: ${error instanceof Error ? error.name : "thrown"}`);
  }
}

export async function run(): Promise<string> {
  properties();
  variables();
  assignments();
  templates();
  interrupted();
  literals();
  sure();
  await waits();
  return lines.join("\n");
}
console.log(await run());
