function later(callback: () => number): number {
  return callback();
}

export function assignedBefore(value: string | undefined): number {
  value = "abc";
  if (value) {
    return later(() => value.length);
  }
  return 0;
}

export function assignedAfter(value: string | undefined): number {
  let total = 0;
  if (value) {
    total = later(() => value.length);
  }
  value = "abc";
  return total;
}

export function neverAssigned(value: string | undefined): number {
  if (value) {
    return later(() => value.length);
  }
  return 0;
}

export function localLet(input: string | undefined): number {
  let text = input;
  let count = 0;
  if (text) {
    count = later(() => text.length);
  }
  text = undefined;
  return count;
}
