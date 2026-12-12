function labelled(xs: number[][]): number {
  let hit: number;
  outer: for (const row of xs) {
    for (const x of row) {
      if (x > 0) {
        hit = x;
        break outer;
      }
    }
  }
  return hit;
}
function attempt(f: () => number): number {
  let v: number;
  try {
    v = f();
  } finally {
    console.log("done");
  }
  return v;
}
function caught(f: () => number): number {
  let v: number;
  try {
    v = f();
  } catch {
    console.log("failed");
  }
  return v;
}
function rethrow(f: () => number): number {
  let v: number;
  try {
    v = f();
  } catch (e) {
    throw e;
  }
  return v;
}
function fall(k: number): string {
  let s: string;
  switch (k) {
    case 1:
      s = "one";
      break;
    case 2:
      s = "two";
    // falls through
    case 3:
      return "three";
    default:
      s = "many";
  }
  return s;
}
function narrowed(xs: (string | undefined)[]): number {
  let n = 0;
  for (const x of xs) {
    if (x === undefined) {
      continue;
    }
    n += x.length;
  }
  return n;
}
function thrown(x: string | undefined): number {
  if (x === undefined) {
    throw new Error("none");
  }
  return x.length;
}
function late(x: string | null): number {
  let y = x;
  if (y === null) {
    y = "z";
  }
  return y.length;
}
function nodefault(k: number): string {
  let s: string;
  switch (k) {
    case 1:
      s = "one";
      break;
    case 2:
      s = "two";
      break;
  }
  return s;
}
function early(k: number): string {
  let s: string;
  switch (k) {
    case 1:
      break;
    default:
      s = "x";
  }
  return s;
}
function grouped(k: number): string {
  let s: string;
  switch (k) {
    case 1:
    case 2:
      s = "low";
      break;
    default:
      s = "high";
  }
  return s;
}
function kinds(k: "a" | "b", n: number): number {
  switch (k) {
    case "a":
      return 1;
    case "c":
      return 2;
  }
  switch (n) {
    case 1:
      return 3;
    case "1":
      return 4;
  }
  return 0;
}
function endless(xs: number[]): number {
  let first: number;
  outer: while (true) {
    for (const x of xs) {
      if (x > 0) {
        break outer;
      }
      first = x;
    }
    first = 0;
    break;
  }
  return first;
}
function block(flag: boolean): number {
  let v: number;
  done: {
    if (flag) {
      break done;
    }
    v = 1;
  }
  return v;
}
export { endless, block, kinds, labelled, attempt, caught, rethrow, fall, narrowed, thrown, late, nodefault, early, grouped };
