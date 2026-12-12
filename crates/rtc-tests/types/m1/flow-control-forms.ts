function spins(flag: boolean): number {
  if (flag) {
    while (true) {}
  } else {
    return 1;
  }
}
function toggles(flag: boolean): number {
  while (true) {
    if (flag) {
      flag = false;
    } else {
      flag = true;
    }
    try {
      flag = !flag;
    } catch {
      flag = false;
    }
  }
}
function cases(value: number, flag: boolean): number {
  switch (value) {
    case 1:
      if (flag) {
        return 1;
      } else {
        return 2;
      }
    case 2:
      return 3;
  }
  return 4;
}
class Guarded {
  count = 0;
  get attempt(): number {
    try {
      this.count = 1;
    } catch {
      this.count = 2;
    }
    return this.count;
  }
}
export { spins, toggles, cases, Guarded };
