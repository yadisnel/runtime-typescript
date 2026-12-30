
export let state = Math.random() > 2 ? "on" : undefined;
const isOn = state !== undefined;
export const a1 = isOn ? state.length : 0;

let inner = Math.random() > 2 ? "on" : undefined;
const isInner = inner !== undefined;
export const a2 = isInner ? inner.length : 0;

let later = Math.random() > 2 ? "on" : undefined;
const isLater = later !== undefined;
export const a3 = isLater ? later.length : 0;
export function change(): void {
  later = undefined;
}

let listed = Math.random() > 2 ? "on" : undefined;
const isListed = listed !== undefined;
export const a4 = isListed ? listed.length : 0;
export { listed };

export function local(value: string | undefined, all: (string | undefined)[]): number {
  let one = value;
  const isOne = one !== undefined;
  const reset = (): void => {
    one = undefined;
  };
  reset();
  let two = value;
  const isTwo = two !== undefined;
  [two] = all;
  let three = value;
  const isThree = three !== undefined;
  for (three of all) {
    reset();
  }
  return (isOne ? one.length : 0) + (isTwo ? two.length : 0) + (isThree ? three.length : 0);
}

export function given(value: string | undefined): number {
  const isGiven = value !== undefined;
  const reset = (): void => {
    value = undefined;
  };
  reset();
  return isGiven ? value.length : 0;
}

export function closures(value: string | undefined, all: (string | undefined)[]): (() => number)[] {
  let one = value;
  let two = value;
  if (one === undefined || two === undefined) {
    return [];
  }
  const made = [(): number => one.length, (): number => two.length];
  [one] = all;
  for (two of all) {
    made.pop();
  }
  return made;
}

export function shadowed(value: string | undefined): number {
  let one = value;
  const isOne = one !== undefined;
  {
    let one = 1;
    one += 1;
    if (one > 3) {
      return one;
    }
  }
  return isOne ? one.length : 0;
}

export function caught(): number {
  try {
    return 1;
  } catch (error) {
    const isText = typeof error === "string";
    const reset = (): void => {
      error = 1;
    };
    reset();
    return isText ? error.length : 0;
  }
}

export function taken(box: { value: string | undefined; next: string | undefined }): (() => number)[] {
  let { value, next } = box;
  const isValue = value !== undefined;
  const isNext = next !== undefined;
  if (value === undefined || next === undefined) {
    return [];
  }
  const made = [(): number => value.length, (): number => next.length, (): number => (isNext ? next.length : 0)];
  value = isValue ? box.next : undefined;
  return made;
}

export function each(all: (string | undefined)[]): (() => number)[] {
  const made: (() => number)[] = [];
  for (let one of all) {
    const isOne = one !== undefined;
    if (one !== undefined) {
      made.push(() => one.length);
    }
    one = undefined;
    made.push(() => (isOne ? one.length : 0));
  }
  for (let two of all) {
    if (two !== undefined) {
      made.push(() => two.length);
    }
  }
  return made;
}

export function scopes(value: string | undefined): (() => number)[] {
  let one = value;
  let two = value;
  if (one === undefined || two === undefined) {
    return [];
  }
  const made = [(): number => one.length, (): number => two.length];
  for (let one = 0; one < 2; one += 1) {
    made.pop();
  }
  const change = (): void => {
    {
      const two = 1;
      made.length = two;
    }
    two = undefined;
  };
  change();
  return made;
}
