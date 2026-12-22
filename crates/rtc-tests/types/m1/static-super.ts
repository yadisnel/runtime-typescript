class Base {
  static made = 1;
  static create(name: string): Base {
    return new Base(name);
  }
  constructor(public name: string) {}
  label(): string {
    return this.name;
  }
}

class Derived extends Base {
  static override create(name: string): Base {
    const wrong: number = super.create(name);
    const made: number = super.made;
    super.create(made);
    super.label();
    return super.create(name);
  }
  override label(): string {
    super.create("x");
    return super.label() + super.missing;
  }
}
