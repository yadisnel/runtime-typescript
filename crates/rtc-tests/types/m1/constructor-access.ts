class Open {
  constructor(public x: number) {}
}
class Guarded {
  protected constructor(public x: number) {}
  static make(): Guarded {
    return new Guarded(1);
  }
}
class Hidden {
  private constructor(public x: number) {}
  static make(): Hidden {
    return new Hidden(1);
  }
}
class FromGuarded extends Guarded {
  constructor() {
    super(1);
  }
  copy(): Guarded {
    return new Guarded(2);
  }
}
class FromHidden extends Hidden {}

class Mixed {
  public constructor(value: boolean);
  protected constructor(value: number);
  private constructor(value: boolean | number) {}
}

class Defaults extends Open {
  constructor(y = this.x) {
    super(y);
  }
}

const opened = new Open(1);
const guarded = new Guarded(1);
const hidden = new Hidden(1);

export { opened, guarded, hidden, FromGuarded, FromHidden, Mixed, Defaults };
