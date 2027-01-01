// A generic function whose code serves all its types is a value, alone or in a list or an object.
function shown<T>(value: T): string {
  return String(value);
}

function next<T extends number>(value: T): number {
  return value + 1;
}

function size<T extends { length: number }>(value: T): number {
  return value.length;
}

shown.count = 2;

const bare = function (): void {};
bare.first = "a";
bare.second = 2;

const sign = <T,>(value: T): string => typeof value;

class Tools {
  next = next;
}

function pick(up: boolean): (value: number) => number {
  return up ? next : (value) => value - 1;
}

function kept(value: unknown): string {
  return typeof value;
}

function same<T>(value: T): T {
  return value;
}

function itself<T>(value: T): T {
  return value;
}

export function run(): string {
  const held = shown;
  const list = [next];
  const tools = { shown, plus: next };
  const long = size;
  const kind = sign;
  return [
    `${held(1)} ${held("a")} ${held(true)}`,
    `${list.length} ${list.map((one) => one(1)).join()}`,
    `${tools.shown(2)} ${tools.plus(2)} ${new Tools().next(3)}`,
    `${long("abc")} ${long([1])}`,
    `${kind(1)} ${kind("a")}`,
    `${pick(true)(1)} ${pick(false)(1)}`,
    `${kept(same)} ${[same as unknown].length} ${kept(shown)}`,
    `${Object.keys(shown).join()} ${Object.values(shown).join()} ${Object.keys(next).length}`,
    `${Object.keys(bare).join()} ${Object.entries(bare).join(";")}`,
    `${kept(Boolean)} ${itself(Boolean)(1)} ${Object.isFrozen(Boolean)}`,
  ].join("\n");
}
