// Reads the numbers and the texts of an answer of native code one after another.

import type { Call } from "../lang/calls.ts";

export class Reader {
  readonly #call: Call;
  #number: i64 = 0;
  #text: i64 = 0;

  constructor(call: Call) {
    this.#call = call;
  }

  number(): f64 {
    const read = this.#call.numberAt(this.#number);
    this.#number += 1;
    return Number(read);
  }

  text(): string {
    const read = this.#call.textAt(this.#text);
    this.#text += 1;
    return read;
  }
}
