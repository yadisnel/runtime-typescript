// @filename: shapes.ts
export const width = 1;

// @filename: main.ts
import type defer * as shapes from "./shapes";
import type * as sizes from "./shapes";

class Base {}

class Twice extends Base {
  static static first = 1;
  public /* twice */ static static second(): void {}
  static // a line
    static #hidden = 2;
  static static #method(): void {}
  static static = 3;
  static one = Twice.#hidden;
  static two(): void {
    Twice.#method();
  }
}
