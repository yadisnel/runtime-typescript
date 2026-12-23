// A write that runs before the declaration of its variable.
early = 1;
let early = 0;

export class Holder {
  static {
    shared = 2;
  }
  static later() {
    shared = 3;
  }
}
let shared = 0;

export async function wait(ready: Promise<number>) {
  enum Level {
    Low = await ready, // An enum is evaluated outside the function.
  }
  return Level;
}
