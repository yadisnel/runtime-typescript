class Overloaded {
  constructor(a: number);
  constructor(a: string);
  constructor(a: number | string) {}
  normal(): void;
  normal(): void {}
  beforeField(): void;
  field = 1;
  renamed(): void;
  other(): void {}
  lonely(): void;
  another(): void;
  set [1 + 1](value) {}
  [2 + 2];
  copy = this["field"];
  get maybe(): number {
    if (this.field > 0) {
      return 1;
    }
    return 2;
  }
  get attempt(): number {
    try {
      return 1;
    } catch {
      return 2;
    }
  }
}
function needsMore(a: number): void;
function needsMore(a: number, b: number): void {}
function unrelated(a: string): void;
function unrelated(a: number): void {}
function inside(): number {
  const [first, ...others] = [1, 2, 3];
  const quick = async () => "fast";
  const restParams = (...[a, b]) => a;
  let definite!: number;
  return first + others.length + definite;
}
function quietReturn(flag: boolean): void {
  if (flag) {
    return;
  }
}
function untypedReturn(flag: boolean) {
  if (flag) {
    return;
  }
  return 1;
}
async function awaited() {
  return 1;
}
function switching(value: null): number {
  switch (value) {
    case null:
      return 1;
  }
}
function leaves(flag: boolean): number {
  while (true) {
    try {
      break;
    } catch {
      break;
    }
  }
  try {
    return 1;
  } finally {
  }
}
function branchesOut(flag: boolean): number {
  for (;;) {
    if (flag) {
      break;
    } else {
      continue;
    }
  }
  return 0;
}
function untypedArray([a, ...r]) {
  return a + r;
}
function untypedObject({ x, ...others }) {
  return x + others;
}
export { untypedArray, untypedObject };
export { Overloaded, needsMore, unrelated, inside, quietReturn, untypedReturn, awaited, switching, leaves, branchesOut };
