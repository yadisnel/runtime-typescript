// A component that catches what its children throw gives the error to a function that is beside them, in the same object.
// Who catches the error of a page at once keeps nothing of it, and one that a function lets go lives as long as who gets it.
type Write = (to: Output) => void;

class Output {
  readonly parts: string[] = [];
  put(element: Element): void {
    if (typeof element === "string") {
      this.parts.push(element);
    } else {
      element.write(this);
    }
  }
}

class Html {
  readonly write: Write;
  constructor(write: Write) {
    this.write = write;
  }
}

type Element = Html | string;

const kept: string[] = [];

function each<T>(props: { of: readonly T[]; children: (value: T) => Element }): Element {
  return new Html((to) => {
    for (const value of props.of) {
      to.put(props.children(value));
    }
  });
}

function boundary(props: { fallback: (error: Error) => Element; children: Element }): Element {
  return new Html((to) => {
    try {
      to.put(props.children);
    } catch (error) {
      to.put(props.fallback(error instanceof Error ? error : new Error("unknown")));
    }
  });
}

function list(): Element {
  const names = ["a", "b"];
  const children = each({ of: names, children: (name) => name });
  return boundary({ fallback: (error) => error.message, children });
}

function render(element: Element): string {
  const to = new Output();
  to.put(element);
  return to.parts.join("");
}

function uncaught(): number {
  const numbers = ["c"];
  return kept.push(render(each({ of: numbers, children: (name) => name })));
}

function caught(): number {
  try {
    return kept.push(render(list()));
  } catch (error) {
    return error instanceof Error ? error.message.length : 0;
  }
}

// The server calls it for each request.
export function fetch(): number {
  return caught() + uncaught();
}
