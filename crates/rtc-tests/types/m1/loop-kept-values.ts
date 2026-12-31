// What a variable holds at the start of the next turn: a value that another takes the place of in the same turn is not it.
declare const more: boolean;
declare function open(): number;
declare function opened(): Promise<number>;
declare function use(value: number): void;
export async function again() {
  let held: number | undefined = open();
  try {
    while (more) {
      use(held);
      if (more) {
        const broken = held;
        held = undefined;
        use(broken);
        held = await opened();
      } else {
        held = open();
      }
    }
  } finally {
    use(held); // `opened` may have failed.
  }
}
export function turns() {
  let held: number | undefined = open();
  for (;;) {
    use(held);
    held = undefined;
    if (more) {
      held = 1;
      continue;
    }
    held = open();
  }
}
export function leaves() {
  let held: number | undefined = open();
  while (more) {
    use(held);
    held = undefined;
    if (more) {
      break;
    }
    held = 2;
  }
  use(held); // The `break` leaves nothing in it.
}
export function goes() {
  let held: number | undefined = open();
  while (more) {
    use(held); // The `continue` leaves nothing in it.
    held = undefined;
    if (more) {
      continue;
    }
    held = 2;
  }
}
export function sometimes() {
  let held: number | undefined = open();
  while (more) {
    use(held); // The inner loop may not run.
    held = undefined;
    for (const value of [1, 2]) {
      held = value;
    }
  }
}
export function outer() {
  let held: number | undefined = open();
  next: while (more) {
    use(held); // The inner `continue` leaves nothing in it.
    held = undefined;
    while (more) {
      continue next;
    }
    held = 3;
  }
}
export function updates() {
  let held: number | undefined = open();
  for (let at = 0; at < 3; held = at) {
    use(held);
    held = undefined;
    at += 1;
  }
}
