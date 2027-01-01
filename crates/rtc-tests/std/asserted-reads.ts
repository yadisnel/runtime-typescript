// An `as` with the declared type of a place reads the value that the place holds now, whatever the type that an
// assignment before a call left it with.

interface Item {
  id: string;
}

let chosen: Item | null = null;
let state: "on" | "off" = "off";
let count: number | undefined;
let held: string | number = 1;

class Box {
  item: Item | undefined = undefined;
  static last: Item | null = null;
  fill(): void {
    this.item = { id: "box" };
    Box.last = { id: "last" };
  }
}

function change(): void {
  chosen = { id: "chosen" };
  state = "on";
  held = "text";
}

export function run(): string {
  const lines: string[] = [];
  chosen = null;
  state = "off";
  held = 1;
  change();
  lines.push(
    `${(chosen as Item | null)?.id} ${state as string} ${(state as "on" | "off") === "on"}`,
  );
  lines.push(`${typeof (held as unknown)} ${(held as string | number).toString()}`);
  count = undefined;
  [1, 2].forEach((value) => {
    count = value;
  });
  lines.push(`${(count as number | undefined) ?? 0}`);
  const box = new Box();
  box.item = undefined;
  Box.last = null;
  box.fill();
  lines.push(`${(box.item as Item | undefined)?.id} ${(<Item | null>Box.last)?.id}`);
  let found: Item | undefined;
  for (const id of ["a", "b"]) {
    (() => {
      found = { id };
    })();
  }
  const last = (found as Item | undefined)?.id ?? "none";
  lines.push(last);
  return lines.join("\n");
}
