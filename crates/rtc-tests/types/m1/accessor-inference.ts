// A member without a type or a value takes them from what the constructor or a static block assigns; an `accessor`
// counts as a field for the order of initialization and as an accessor for `super`.

export class Inferred {
  static {
    this.shared = 1;
  }
  accessor width;
  accessor "full name";
  accessor 0;
  plain;
  #hidden;
  constructor() {
    this.width = 1;
    this["full name"] = "Ada";
    this[0] = true;
    this.plain = 2;
    this.#hidden = 3;
  }
}

export class Unassigned {
  accessor lonely;
  static accessor alone;
  plain;
  #hidden;
  constructor(other: Unassigned) {
    // Neither another object nor a function inside gives the field its type.
    other.lonely = 1;
    const later = () => {
      this.plain = 1;
    };
    later();
  }
}

export class Order {
  static {
    this.count = 1;
    this.total += 1;
    Order.size = 1;
  }
  static accessor count: number;
  static total: number;
  static size: number;
  first = (this.second = 1);
  second = 2;
  third = (this.#fourth = 1);
  #fourth = 4;
  static {
    this.count = 2;
  }
}

export class Needed {
  accessor given: number = 1;
  accessor missing: number;
}

class Base {
  accessor label = "base";
  plain = "base";
}

export class Derived extends Base {
  read() {
    return super.label;
  }
  readPlain() {
    return super.plain;
  }
}
