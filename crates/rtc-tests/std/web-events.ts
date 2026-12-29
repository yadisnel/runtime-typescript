// `Event`, `CustomEvent`, `EventTarget`, `AbortController` and `AbortSignal` (021 FR-007), where Node follows the DOM.
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

function dispatched(): void {
  const target = new EventTarget();
  const event = new Event("a", { cancelable: true });
  target.addEventListener("a", (given) => {
    out("first", given === event, given.target === target, given.currentTarget === target, given.composedPath().length);
    given.preventDefault();
  });
  target.addEventListener("a", (given) => {
    out("second", given.defaultPrevented);
    given.stopImmediatePropagation();
  });
  target.addEventListener("a", () => out("never"));
  target.addEventListener("b", () => out("other type"));
  out(target.dispatchEvent(event), event.target === target, event.currentTarget, event.composedPath().length);
  out(event.type, event.bubbles, event.cancelable, event.composed, event.isTrusted, event.timeStamp > 0);
  out(target.dispatchEvent(new Event("none")), target.dispatchEvent(new Event("b", { bubbles: true, composed: true })));
}

class Letters {
  seen = 0;
  handleEvent(event: Event): void {
    this.seen += event.type.length;
  }
}

function options(): void {
  const target = new EventTarget();
  let calls = 0;
  const count = (): void => {
    calls++;
  };
  target.addEventListener("a", count);
  target.addEventListener("a", count);
  target.addEventListener("a", count, true);
  target.addEventListener("a", count, { capture: true });
  target.dispatchEvent(new Event("a"));
  out("listeners", calls);
  target.removeEventListener("a", count, { capture: true });
  target.dispatchEvent(new Event("a"));
  target.removeEventListener("a", count);
  target.dispatchEvent(new Event("a"));
  out("after removing", calls);
  target.addEventListener("b", count, { once: true });
  target.dispatchEvent(new Event("b"));
  target.dispatchEvent(new Event("b"));
  out("once", calls);
  const passive = new Event("c", { cancelable: true });
  target.addEventListener("c", (event) => event.preventDefault(), { passive: true });
  out("passive", target.dispatchEvent(passive), passive.defaultPrevented);
  const fixed = new Event("d");
  target.addEventListener("d", (event) => event.preventDefault());
  out("not cancelable", target.dispatchEvent(fixed), fixed.defaultPrevented);
  target.addEventListener("e", null);
  target.removeEventListener("e", null);
  const listener = new Letters();
  target.addEventListener("e", listener);
  target.addEventListener("e", listener);
  target.dispatchEvent(new Event("e"));
  out("object", listener.seen);
}

function changedOnTheWay(): void {
  const target = new EventTarget();
  const removed = (): void => out("removed");
  target.addEventListener("a", () => {
    out("early");
    target.removeEventListener("a", removed);
  });
  target.addEventListener("a", removed);
  target.dispatchEvent(new Event("a"));
  target.dispatchEvent(new Event("a"));
  const inner = new Event("inner");
  target.addEventListener("outer", () => out("inside", target.dispatchEvent(inner)));
  target.addEventListener("inner", () => out("inner"));
  target.dispatchEvent(new Event("outer"));
}

function custom(): void {
  const target = new EventTarget();
  target.addEventListener("a", (event) => {
    if (event instanceof CustomEvent) {
      out("custom", event.detail);
    }
  });
  target.dispatchEvent(new CustomEvent("a", { detail: 5 }));
  target.dispatchEvent(new CustomEvent("a"));
  target.dispatchEvent(new Event("a"));
  const event = new CustomEvent("b", { detail: { n: 1 }, cancelable: true });
  out(event.detail?.n, event.type, event.cancelable, event instanceof Event);
}

class Counter extends EventTarget {
  #n = 0;
  add(): void {
    this.#n++;
    this.dispatchEvent(new CustomEvent("change", { detail: this.#n }));
  }
  get n(): number {
    return this.#n;
  }
}

function extended(): void {
  const counter = new Counter();
  counter.addEventListener("change", (event) => out("change", event.target === counter, counter.n));
  counter.add();
  counter.add();
}

function exceptions(): void {
  const error = new DOMException("what", "NotFoundError");
  out(error.name, error.message, error, error instanceof DOMException, error instanceof Error);
  out(new DOMException().name, `[${new DOMException().message}]`, new DOMException("only"));
}

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof Error ? error.name : "other";
  }
}

function aborted(): void {
  const controller = new AbortController();
  const { signal } = controller;
  out(signal.aborted, signal.reason, thrown(() => signal.throwIfAborted()), signal instanceof EventTarget);
  signal.addEventListener("abort", (event) => out("listener", event.type, event.isTrusted, event.target === signal));
  signal.onabort = () => out("replaced");
  signal.onabort = (event) => out("onabort", event.type, signal.aborted);
  signal.addEventListener("abort", () => out("last"), { once: true });
  controller.abort();
  controller.abort(new Error("late"));
  out(signal.aborted, signal.reason, thrown(() => signal.throwIfAborted()));
  signal.addEventListener("abort", () => out("never"));
  const other = new AbortController();
  const reason = new RangeError("mine");
  other.signal.onabort = () => out("never");
  other.signal.onabort = null;
  other.abort(reason);
  out(other.signal.reason === reason, other.signal.onabort, thrown(() => other.signal.throwIfAborted()));
  const made = AbortSignal.abort();
  out(made.aborted, made.reason, AbortSignal.abort(reason).reason === reason);
}

function removedBySignal(): void {
  const target = new EventTarget();
  const controller = new AbortController();
  target.addEventListener("a", () => out("while not aborted"), { signal: controller.signal });
  target.dispatchEvent(new Event("a"));
  controller.abort();
  target.dispatchEvent(new Event("a"));
  target.addEventListener("a", () => out("never"), { signal: controller.signal });
  target.dispatchEvent(new Event("a"));
}

function any(): void {
  const [one, two] = [new AbortController(), new AbortController()];
  const either = AbortSignal.any([one.signal, two.signal]);
  const nested = AbortSignal.any([either, one.signal]);
  one.signal.addEventListener("abort", () => out("source", either.aborted, nested.aborted));
  either.addEventListener("abort", () => out("either", nested.aborted));
  nested.addEventListener("abort", () => out("nested"));
  out(either.aborted, nested.aborted, AbortSignal.any([]).aborted);
  const reason = new Error("why");
  one.abort(reason);
  two.abort();
  out(either.reason === reason, nested.reason === reason);
  out(AbortSignal.any([new AbortController().signal, AbortSignal.abort(reason), two.signal]).reason === reason);
}

async function timed(): Promise<void> {
  const signal = AbortSignal.timeout(5);
  out(signal.aborted, thrown(() => AbortSignal.timeout(-1)), thrown(() => AbortSignal.timeout(Number.NaN)));
  const joined = AbortSignal.any([signal, AbortSignal.timeout(60_000)]);
  await new Promise<void>((resolve) => {
    joined.addEventListener("abort", () => resolve());
  });
  out(signal.aborted, signal.reason, joined.reason === signal.reason);
}

export async function run(): Promise<string> {
  dispatched();
  options();
  changedOnTheWay();
  custom();
  extended();
  exceptions();
  aborted();
  removedBySignal();
  any();
  await timed();
  return lines.join("\n");
}
