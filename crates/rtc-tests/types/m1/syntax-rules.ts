// @filename: shapes.ts
export const width = 1;

// @filename: main.ts
import defer * as later from "./shapes";

type Open = { [Key in "a" | "b"] };
type Closed = { [Key in "a" | "b"]: number };
const closed: Closed = { a: 1, b: later.width };

function branches(flag: boolean): void {
  if (flag)
    type Lone = [];
  else
    interface Alone {}
  while (flag)
    type InWhile = [];
  do
    type InDo = [];
  while (flag);
  for (;;)
    type InFor = [];
}

function loops(list: string[]): void {
  for (const item of list)
    type InOf = [];
  if (list.length > 0) {
    type Held = [];
    const held: Held = [];
    held.length;
  }
}

class Blocks {
  static ready = false;
  @mark
  static {
    Blocks.ready = true;
  }
  static {
    Blocks.ready = false;
  }
}

module "quoted" {
}
