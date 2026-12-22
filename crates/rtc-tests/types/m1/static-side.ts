// The statics of a class fit those of its base, as its instances fit the base's (TS2417); access counts (TS2415).
class Base {
  static label: string = "";
  static size(text: string): number {
    return text.length;
  }
  private static hidden = 1;
  static shown = 1;
  static get total(): number {
    return 1;
  }
}
class OtherType extends Base {
  static override label: number = 1;
}
class OtherParameter extends Base {
  static override size(text: number): number {
    return text;
  }
}
class Redeclared extends Base {
  private static override hidden = 2;
}
class Hides extends Base {
  private static override shown = 2;
}
class Fits extends Base {
  static override size(): number {
    return 0;
  }
  static override shown = 3;
  static extra = true;
  static #label = 1;
  static label2(): number {
    return Fits.#label;
  }
}
class OfAccessor extends Base {
  static override total = "";
}
class Generic<T> {
  static make = 1;
  constructor(public value: T) {}
}
class OfGeneric extends Generic<string> {
  static override make = "a";
}
export const named = class extends Base {
  static override label = 1;
};

// An instance that does not fit already says so: its statics are not compared.
class Both {
  held: string = "";
  static held: string = "";
}
class NeitherSide extends Both {
  override held: number = 1;
  static override held: number = 1;
}

class Point {
  x: number = 0;
}
class Optional extends Point {
  constructor(public override x?: number) {
    super();
  }
}
class Text extends Point {
  constructor(public override x: string) {
    super();
  }
}
class Same extends Point {
  constructor(public override x: number) {
    super();
  }
}

// An interface takes the private and protected members of the classes it extends, and cannot declare them again.
class Open {
  value = 1;
}
class Closed {
  private value = 1;
}
class Guarded {
  protected value = 1;
}
interface Twice extends Open, Closed {}
interface Declares extends Closed {
  value: number;
}
interface DeclaresGuarded extends Guarded {
  value: number;
}
interface Adds extends Closed {
  other: number;
}
export type All = [OtherType, OtherParameter, Redeclared, Hides, Fits, OfAccessor, OfGeneric, NeitherSide, Optional, Text, Same, Twice, Declares, DeclaresGuarded, Adds];

// A method is compared with what the base has under its name before its own result is known.
class Returns {
  size() {
    return 1;
  }
}
class ReturnsMore extends Returns {
  override size(least: number) {
    return least;
  }
}
export const more = new ReturnsMore();
