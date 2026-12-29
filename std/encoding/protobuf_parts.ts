// The parts that `packed` tells of a value, as a tree: a message is written after the length that it has.

import { END, KEY, LIST, MAP } from "./parts.ts";

/** A value, or a list or an object with those inside it. */
export class Part {
  readonly inside: Part[] = [];
  readonly keys: string[] = [];

  constructor(readonly kind: i32, readonly count: i64, readonly held: unknown) {}

  /** The value of a key, if the object has it. */
  under(key: string): Part | undefined {
    const at = this.keys.indexOf(key);
    return at < 0 ? undefined : this.inside[at];
  }
}

/** Makes the tree of a value. */
export class Parts {
  readonly #root = new Part(LIST, 0, undefined);
  readonly #open: Part[] = [this.#root];

  tell(kind: i32, count: i64, held: unknown): void {
    if (kind === END) {
      this.#open.pop();
      return;
    }
    const around = this.#open.at(-1) ?? this.#root;
    if (kind === KEY) {
      around.keys.push(typeof held === "string" ? held : "");
      return;
    }
    const part = new Part(kind, count, held);
    around.inside.push(part);
    if (kind === LIST || kind === MAP) {
      this.#open.push(part);
    }
  }

  value(): Part {
    return this.#root.inside[0] ?? this.#root;
  }
}
