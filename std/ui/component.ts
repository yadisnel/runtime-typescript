// The calls of the components, and what they ask of the page around them.
import { type Element, Html, nearest, type Output } from "./html.ts";

/** The code of a component that asks for what is around it when nobody renders it. */
const NO_CONTEXT = "ERR_UI_CONTEXT";

/** A component that is being called. */
class Call {
  readonly to: Output;
  /** What the calls of `resource` asked for, in order: the component finds it here when it runs again. */
  readonly requests: object[] = [];
  /** How many calls of `resource` it has made this time. */
  next: i32 = 0;

  constructor(to: Output) {
    this.to = to;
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

/** The component that runs: none after its first `await`. */
let current: Call | null = null;

export function calling(): Call {
  if (current === null) {
    const error = new Error("A component asks for this before its first 'await'");
    error.code = NO_CONTEXT;
    throw error;
  }
  return current;
}

/** Writes in `to` what `component` gives. */
export function writeComponent(to: Output, component: () => Element): void {
  run(new Call(to), to, component);
}

function run(call: Call, to: Output, component: () => Element): void {
  const outer = current;
  current = call;
  call.next = 0;
  let given: Element = null;
  try {
    given = component();
  } catch (error) {
    if (!(error instanceof Suspended)) {
      throw error;
    }
    given = again(call, error.until, component);
  } finally {
    current = outer;
  }
  to.element(given);
}

async function again(call: Call, until: Promise<void>, component: () => Element): Promise<Element> {
  await until;
  return new Html((to) => run(call, to, component));
}

/** What the nearest component of `key` around the one that runs gave. */
export function given(key: object): unknown {
  return nearest(calling().to.around, key)?.value;
}
