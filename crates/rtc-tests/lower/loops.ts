function loops(limit: number): string {
  let out = "";
  for (let i = 0, step = 1; i < limit; i += step) {
    if (i === 1) {
      continue;
    }
    if (i > 4) {
      break;
    }
    out += i;
  }
  let n = 3;
  while (n > 0) {
    out += "w" + n;
    n--;
  }
  do {
    n++;
    if (n === 2) continue;
    out += "d" + n;
  } while (n < 4);
  outer: for (let a = 0; ; a++) {
    for (let b = 0; b < 3; b++) {
      if (b === 1) continue outer;
      if (a === 3) break outer;
      out += "(" + a + b + ")";
    }
  }
  block: {
    if (limit > 0) break block;
    out += "unreached";
  }
  return out;
}

export function run(): string {
  return loops(10);
}
