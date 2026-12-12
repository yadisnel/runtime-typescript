class Base {
  private secret = 1;
  protected shared = 2;
  open = 3;
  #own = 4;
  read(): number {
    return this.#own;
  }
}

class SameSecret extends Base {
  private secret = 5;
}

class Narrowed extends Base {
  private shared = 6;
}

class Hidden extends Base {
  protected open = 7;
}

class Widened extends Base {
  override shared = 8;
  #own = 9;
  value(): number {
    return this.#own;
  }
}

export { SameSecret, Narrowed, Hidden, Widened };
