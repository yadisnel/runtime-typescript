// @environment
// A variable without a type holds what an inner function gave it, though the outer code sees no assignment.

function show(value: unknown): string {
  return value instanceof Error ? value.message : `${typeof value} ${String(value)}`;
}

function now(action: () => void): void {
  action();
}

async function soon(action: () => void): Promise<void> {
  await Promise.resolve();
  action();
}

function callbacks(): string[] {
  let text;
  now(() => {
    text = "given";
  });
  let number;
  function set(): void {
    number = 7;
  }
  set();
  let object;
  now(() => {
    object = new Error("held");
  });
  let gone;
  gone = 1;
  now(() => {
    gone = undefined;
  });
  let nothing = null;
  now(() => {
    nothing = "something";
  });
  let several;
  now(() => {
    several = 1;
    several = "two";
  });
  let pattern;
  now(() => {
    [pattern] = [4];
  });
  let never;
  const shown = [
    show(number),
    show(object),
    show(gone),
    show(nothing),
    show(several),
    show(pattern),
    show(never),
  ];
  return [`${text}`, ...shown];
}

function changes(isSet: boolean): string[] {
  let changed;
  changed = 1;
  const before = show(changed);
  now(() => {
    changed = "later";
  });
  let maybe;
  if (isSet) {
    maybe = 1;
  }
  now(() => {
    maybe = "both";
  });
  let updated;
  updated = 1;
  now(() => {
    updated = 5;
  });
  updated += 1;
  let tested;
  now(() => {
    tested = "set";
  });
  const isUndefined = tested === undefined;
  return [before, show(changed), show(maybe), show(updated), `${isUndefined}`];
}

function loops(): string[] {
  const read: string[] = [];
  let last;
  for (const turn of [1, 2]) {
    read.push(show(last));
    now(() => {
      last = turn;
    });
  }
  let both;
  for (const turn of [1, 2]) {
    both = turn;
    read.push(show(both));
    now(() => {
      both = "inner";
    });
  }
  return [...read, show(last), show(both)];
}

async function waits(): Promise<string[]> {
  let kept;
  const going = soon(() => {
    kept = "late";
  });
  const before = show(kept);
  await going;
  let made;
  const make = async (): Promise<void> => {
    await Promise.resolve();
    made = 3;
  };
  await make();
  return [before, show(kept), show(made)];
}

/** An inner function reads what another one may have changed since. */
async function inside(): Promise<string[]> {
  let shared;
  const read: string[] = [];
  const first = async (): Promise<void> => {
    shared = 1;
    read.push(show(shared));
    await Promise.resolve();
    read.push(show(shared));
  };
  const second = (): void => {
    shared = "changed";
  };
  const going = first();
  second();
  await going;
  let steady;
  steady = 2;
  const later = (): string => show(steady);
  return [...read, later()];
}

/** The value has no type either. */
function reason(): string {
  let recorded;
  const stream = new ReadableStream<string>({
    cancel(given) {
      recorded = given;
    },
  });
  void stream.cancel(new Error("no more"));
  return show(recorded);
}

/** Code that counts on the type that the compiler sees gets an error, and never a value read as one of another type. */
function wrong(): string[] {
  let count;
  count = 1;
  now(() => {
    count = "many";
  });
  let own;
  now(() => {
    own = 8;
  });
  let value;
  now(() => {
    value = "past the check";
  });
  const found: string[] = [];
  try {
    found.push(`${count + 1}`);
  } catch (error) {
    found.push(show(error));
  }
  try {
    const other = own;
    found.push(show(other));
  } catch (error) {
    found.push(show(error));
  }
  try {
    found.push(checked(value === undefined));
  } catch (error) {
    found.push(show(error));
  }
  return found;
}

/** For the official compiler nothing goes past the condition. */
function checked(isSkipped: boolean): string {
  let value;
  now(() => {
    value = "past the check";
  });
  if (isSkipped || value === undefined) {
    return "none";
  }
  return value;
}

let top;
now(() => {
  top = "module";
});
const ofModule = show(top);

export async function run(): Promise<string> {
  const parts = [
    callbacks(),
    changes(true),
    changes(false),
    loops(),
    await waits(),
    await inside(),
    wrong(),
  ];
  return [...parts.flat(), reason(), ofModule].join("\n");
}
