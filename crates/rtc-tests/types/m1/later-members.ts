// A value of an enum reads no member declared after it, in another declaration of the enum either (TS2651).
enum Level {
  Low = Level.High,
  Mid = Level["High"],
  Base = 1,
  Next = Base + 1,
}
enum Level {
  High = 4,
  Again = Level.Base,
}
class Closed {
  #act(): void {}
  swap(): void {
    this.#act = 1;
  }
}
function decorate(target: undefined, key: string): void {}
class Decorated {
  @decorate
  field = 1;
}
export const all = [Level.Low, new Closed(), new Decorated()];
