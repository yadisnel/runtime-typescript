// A subclass declares again a `protected` member, with its access or as `public`: `this` in the base is still any of
// them, so the methods the base calls stay in the program.
let written = "";

abstract class Base<T> {
  constructor(value: T) {
    this.#start(value);
  }
  protected abstract same(): this;
  #start(value: T): void {
    this.put(value);
  }
  put(value: T): void {
    written = `${written} ${value}`;
  }
}

class Same extends Base<number> {
  protected same(): this {
    return this;
  }
}

class Open extends Base<string> {
  same(): this {
    return this;
  }
}

export function run(): string {
  written = "";
  new Same(3);
  new Open("four").same().put("five");
  return written;
}
