class Base {
  constructor(value?: string) {}
  read(): string {
    return "";
  }
}

class Early extends Base {
  constructor() {
    super.read();
    super();
  }
}

class Outside extends Base {
  static made = super();
}

class Writes {
  set #value(value: number) {}
  run(): number {
    this.#value = 1;
    this.#value += 1;
    return this.#value;
  }
}

class Visibility {
  private get size(): number {
    return 1;
  }
  public set size(value: number) {}
}

class Self extends Self {}
class Generic<T> extends Generic<T> {}

type undefined = string;

const spread = { ..."text", ...1 };

export { Early, Outside, Writes, Visibility, Self, Generic, spread };
