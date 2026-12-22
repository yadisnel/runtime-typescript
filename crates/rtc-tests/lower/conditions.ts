function truth(value: string | number | boolean | null | undefined): string {
  return value ? "yes" : "no";
}

function pick(a: number, b: string | undefined, c: string | null): string {
  const first = (a > 1 && b) || c;
  const second = b ?? c ?? "none";
  return `${first} ${second} ${!(a > 1) || !b}`;
}

function assign(start: string | null, zero: number): string {
  let a = start;
  a ??= "filled";
  let b = zero;
  b ||= 5;
  let c = zero;
  c &&= 9;
  return `${a} ${b} ${c}`;
}

export function run(): string {
  let out = truth("") + truth("a") + truth(0) + truth(0 / 0) + truth(-1) + truth(false) + truth(null) + truth(undefined);
  out += "|" + pick(2, "b", null) + "|" + pick(0, undefined, "c") + "|" + pick(2, "", null) + "|" + pick(2, undefined, null);
  out += "|" + assign(null, 0) + "|" + assign("set", 2);
  if (out === "") {
    return "empty";
  } else if (out !== "x") {
    return out;
  }
  return "never";
}
