function find(xs: number[]): number {
  let found: number;
  let i = 0;
  while (true) {
    if (i >= xs.length) {
      found = -1;
      break;
    }
    if (xs[i] === 0) {
      found = i;
      break;
    }
    i++;
  }
  return found;
}
function early(flag: boolean): string {
  let label: string;
  if (flag) {
    label = "yes";
  } else {
    return "no";
  }
  return label;
}
function skip(xs: number[]): number {
  let last: number;
  for (const x of xs) {
    if (x < 0) {
      continue;
    }
    last = x;
  }
  return last;
}
function maybe(flag: boolean): number {
  let v: number;
  while (flag) {
    v = 1;
    break;
  }
  return v;
}
function again(s: string | undefined): number {
  let n = 0;
  let t = s;
  if (t !== undefined) {
    while (n < 3) {
      n += t.length;
      t = undefined;
    }
  }
  return n;
}
export { find, early, skip, maybe, again };
