const named = "label";
const unique: unique symbol = Symbol();
let dynamic = "other";

class Base {
  [named](): number {
    return 1;
  }
  [unique](): number {
    return 2;
  }
  [dynamic](): number {
    return 3;
  }
}

class Kept extends Base {
  override [named](): number {
    return 4;
  }
  override [unique](): number {
    return 5;
  }
}

class Missing extends Base {
  [named](): number {
    return 6;
  }
  override [dynamic](): number {
    return 7;
  }
}

class Alone {}

class Extra extends Alone {
  override [named](): number {
    return 8;
  }
}

export { Kept, Missing, Extra };
