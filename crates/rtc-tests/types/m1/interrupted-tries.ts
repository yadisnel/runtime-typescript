// A `try` may end at any point, so its `catch` and its `finally` take what each assignment in it leaves.

declare function work(): void;
type Held = string | number | boolean;

export function between(): void {
  let held: Held = 1;
  try {
    held = "a";
    work();
    held = 2;
  } catch {
    const seen: number = held;
  }
}

export function before(): void {
  let held: Held = 1;
  try {
    work();
    held = "a";
    work();
    held = true;
    return;
  } finally {
    const seen: number = held;
  }
}

export function inBranch(flag: boolean): void {
  let held: Held = 1;
  try {
    if (flag) {
      held = "a";
      return;
    }
  } catch {
    held = 2;
  } finally {
    const seen: number = held;
  }
}

export function inLoop(flag: boolean): void {
  let held: Held = 1;
  for (;;) {
    try {
      if (flag) {
        held = "a";
        break;
      }
    } catch {
      held = 2;
    } finally {
      const seen: number = held;
    }
  }
}

export function nestedFinally(): void {
  let held: Held = 1;
  try {
    try {
      held = "a";
      work();
      held = 2;
    } finally {
      work();
    }
    held = 3;
  } catch {
    const seen: number = held;
  }
}

export function nestedCatch(): void {
  let held: Held = 1;
  try {
    try {
      held = "a";
      work();
      held = 2;
    } catch {
      work();
      held = 3;
    }
  } catch {
    const seen: number = held;
  }
}

export function assignedInCatch(): void {
  let held: Held = 1;
  try {
    try {
      work();
    } catch {
      held = "a";
      work();
      held = 2;
    }
  } catch {
    const seen: number = held;
  }
}

export function overwritten(): void {
  let held: Held = 1;
  try {
    try {
      held = "a";
      work();
    } finally {
      held = 2;
    }
  } catch {
    const seen: number = held;
  }
}

export function property(box: { held: Held }): void {
  box.held = 1;
  try {
    box.held = "a";
    work();
    box.held = 2;
  } catch {
    const seen: number = box.held;
  }
}

export function called(): void {
  let held: Held = 1;
  try {
    (() => {
      held = "a";
      work();
      held = 2;
    })();
  } catch {
    const seen: number = held;
  }
}

export function counted(): number {
  let held: number | undefined = 1;
  try {
    held = undefined;
    work();
    held = 2;
  } catch {
    return held;
  }
  return held;
}
