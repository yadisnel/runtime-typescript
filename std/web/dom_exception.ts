// `DOMException` (021 `contracts/api-events-abort.md`).

/** The code of every `DOMException`: its `name` tells one from another (JD-120). */
const CODE = "ERR_DOM_EXCEPTION";

export class DOMException extends Error {
  constructor(message: string = "", name: string = "Error") {
    super(message);
    this.name = name;
    this.code = CODE;
  }
}
