// The values that change and what runs when they do, in the browser (`contracts/client-runtime.md`).

type Getter<T> = () => T;
type Setter<T> = (value: T | ((previous: T) => T)) => void;

export interface SignalOptions<T> {
  equals?: (a: T, b: T) => boolean;
}

/** Nothing that it reads changed. */
const CLEAN: i32 = 0;
/** A `computed` that it reads may give another value. */
const CHECK: i32 = 1;
/** Something that it reads changed. */
const DIRTY: i32 = 2;

/** How many times effects may change what other effects read, one after another. */
const MAX_ROUNDS: i32 = 100;

/** The HTML of the server is not what the island writes. */
export class Mismatch extends Error {
  constructor(expected: string, found: string) {
    super(`The island writes ${expected}, and the server wrote ${found}`);
    this.name = "Mismatch";
  }
}

/** What a component throws when it reads a value that is not there yet. */
export class Suspended extends Error {
  readonly until: Promise<void>;

  constructor(until: Promise<void>) {
    super("A component read a resource before it has a value");
    this.until = until;
  }
}

/** What ends together: an island, or what an effect made the last time that it ran. */
export class Owner {
  readonly outer: Owner | null;
  handler: ((error: Error) => void) | null = null;
  /** What it gives to those inside it, and by which key. */
  key: object | null = null;
  value: unknown = null;
  readonly #ends: (() => void)[] = [];

  constructor(outer: Owner | null) {
    this.outer = outer;
  }

  inner(): Owner {
    return new Owner(this);
  }

  /** The nearest value of `key`. */
  given(key: object): unknown {
    return this.key === key ? this.value : this.outer?.given(key);
  }

  add(end: () => void): void {
    this.#ends.push(end);
  }

  end(): void {
    for (const end of this.#ends.splice(0).reverse()) {
      end();
    }
  }

  fail(error: Error): void {
    const { handler } = this;
    if (handler !== null) {
      try {
        handler(error);
      } catch (again) {
        if (this.outer === null) {
          throw again;
        }
        this.outer.fail(errorOf(again));
      }
    } else if (this.outer !== null) {
      this.outer.fail(error);
    } else {
      throw error;
    }
  }
}

export function errorOf(thrown: unknown): Error {
  return thrown instanceof Error ? thrown : new Error(String(thrown));
}

/** A value that others read, or what reads it, or both. */
class Cell {
  /** Makes its value again and says whether it is another one; none for a signal, and for an effect that ended. */
  update: (() => boolean) | null;
  readonly #isEffect: boolean;
  readonly #readers = new Set<Cell>();
  #sources: Cell[] = [];
  #state: i32;

  constructor(update: (() => boolean) | null, isEffect: boolean) {
    this.update = update;
    this.#isEffect = isEffect;
    this.#state = update === null ? CLEAN : DIRTY;
  }

  /** Has its last value after, and takes note of who reads it: not before, or its first value would be a change for it. */
  read(): void {
    this.refresh();
    const now = reader;
    if (now !== null && !this.#readers.has(now)) {
      now.#sources.push(this);
      this.#readers.add(now);
    }
  }

  /** Tells those that read it that its value is another one. */
  change(): void {
    for (const one of this.#readers) {
      one.#mark(DIRTY);
    }
  }

  #mark(state: i32): void {
    const before = this.#state;
    if (before >= state) {
      return;
    }
    this.#state = state;
    if (before !== CLEAN) {
      return;
    }
    if (this.#isEffect) {
      schedule(this);
    }
    for (const one of this.#readers) {
      one.#mark(CHECK);
    }
  }

  refresh(): void {
    if (this.#state === CHECK) {
      for (const source of this.#sources) {
        source.refresh();
        if (this.#state === DIRTY) {
          break;
        }
      }
    }
    const { update } = this;
    const isDirty = this.#state === DIRTY;
    // What changes while it runs marks it again.
    this.#state = CLEAN;
    if (isDirty && update !== null) {
      this.leave();
      const outer = reader;
      reader = this;
      try {
        if (update()) {
          for (const one of this.#readers) {
            one.#state = DIRTY;
          }
        }
      } finally {
        reader = outer;
      }
    }
  }

  /** Reads nothing from now on. */
  leave(): void {
    for (const source of this.#sources.splice(0)) {
      source.#readers.delete(this);
    }
  }

  /** Leaves what it reads until somebody asks for its value again. */
  rest(): void {
    if (this.#readers.size === 0) {
      this.leave();
      this.#state = DIRTY;
    }
  }
}

/** What reads signals now. */
let reader: Cell | null = null;
let owner: Owner | null = null;
/** The effects that wait for their turn. */
let waiting: Cell[] = [];
let isScheduled = false;
/** How many `batch` are one inside another now. */
let batches = 0;

function schedule(effect: Cell): void {
  waiting.push(effect);
  if (!isScheduled) {
    isScheduled = true;
    queueMicrotask(flush);
  }
}

function flush(): void {
  isScheduled = true;
  try {
    let rounds: i32 = 0;
    let failure: { thrown: unknown } | null = null;
    while (waiting.length > 0) {
      rounds += 1;
      if (rounds > MAX_ROUNDS) {
        waiting = [];
        throw new Error("The effects change what they read without end");
      }
      const now = waiting;
      waiting = [];
      for (const effect of now) {
        try {
          effect.refresh();
        } catch (thrown) {
          // The effects after this one still run.
          failure ??= { thrown };
        }
      }
    }
    if (failure !== null) {
      throw failure.thrown;
    }
  } finally {
    isScheduled = false;
  }
}

/** Runs `f` with `inside` as the owner of what it makes. */
export function owned<T>(inside: Owner | null, f: () => T): T {
  const outer = owner;
  owner = inside;
  try {
    return f();
  } finally {
    owner = outer;
  }
}

/** The owner of what is made now. */
export function own(): Owner {
  return owner ?? new Owner(null);
}

/** Runs `f`, whose code finds `value` by `key`. */
export function within<T>(key: object, value: unknown, f: () => T): T {
  const inside = own().inner();
  inside.key = key;
  inside.value = value;
  onCleanup(() => inside.end());
  return owned(inside, f);
}

export function signal<T>(initial: T, options: SignalOptions<T> = {}): [
  get: Getter<T>,
  set: Setter<T>,
] {
  const equals = options.equals ?? ((a: T, b: T): boolean => Object.is(a, b));
  const cell = new Cell(null, false);
  let value = initial;
  const get = (): T => {
    cell.read();
    return value;
  };
  const set = (given: T | ((previous: T) => T)): void => {
    const next = typeof given === "function" ? (given as (previous: T) => T)(value) : given;
    if (!equals(value, next)) {
      value = next;
      cell.change();
    }
  };
  return [get, set];
}

export function computed<T>(f: () => T): () => T {
  let known: { value: T } | null = null;
  /** What `f` threw, when there is no value: those that read it have it, and read again after a change. */
  let failure: unknown;
  const cell = new Cell(
    () => {
      const before = known;
      known = null;
      try {
        known = { value: f() };
      } catch (thrown) {
        failure = thrown;
        return true;
      }
      return before === null || !Object.is(before.value, known.value);
    },
    false,
  );
  // What it reads may last longer than the island.
  onCleanup(() => cell.rest());
  return () => {
    cell.read();
    if (known === null) {
      throw failure;
    }
    return known.value;
  };
}

/** Runs `f` now, and again after the values that it read change. What it returns runs before the next time. */
export function effect(f: () => void | (() => void)): void {
  const inside = new Owner(owner);
  const cell = new Cell(
    () => {
      inside.end();
      try {
        const end = owned(inside, f);
        if (typeof end === "function") {
          inside.add(end);
        }
      } catch (error) {
        if (error instanceof Mismatch) {
          throw error;
        }
        inside.fail(errorOf(error));
      }
      return false;
    },
    true,
  );
  owner?.add(() => {
    cell.update = null;
    cell.leave();
    inside.end();
  });
  cell.refresh();
}

/** Runs `f`, and the effects of all that it changed before it returns. */
export function batch<T>(f: () => T): T {
  batches += 1;
  let given: T;
  try {
    given = f();
  } finally {
    batches -= 1;
  }
  if (reader === null && batches === 0) {
    flush();
  }
  return given;
}

/** Reads values without running again when they change. */
export function untrack<T>(f: () => T): T {
  const outer = reader;
  reader = null;
  try {
    return f();
  } finally {
    reader = outer;
  }
}

export function onCleanup(f: () => void): void {
  owner?.add(f);
}

/** Runs `f` once, when the elements of the component are in the page. */
export function onMount(f: () => void | (() => void)): void {
  const inside = owner;
  let isGone = false;
  onCleanup(() => {
    isGone = true;
  });
  queueMicrotask(() => {
    if (isGone) {
      return;
    }
    try {
      const end = owned(inside, f);
      if (typeof end === "function") {
        inside?.add(end);
      }
    } catch (error) {
      if (inside === null) {
        throw error;
      }
      inside.fail(errorOf(error));
    }
  });
}

/** Runs `f` as the owner of the effects that it makes, until `dispose` ends them. */
export function root<T>(f: (dispose: () => void) => T): T {
  const inside = new Owner(owner);
  return owned(inside, () => untrack(() => f(() => inside.end())));
}

/** What the owner does with an error of its effects. */
export function onError(f: (error: Error) => void): void {
  if (owner !== null) {
    owner.handler = f;
  }
}
