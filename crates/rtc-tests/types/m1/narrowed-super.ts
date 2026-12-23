// A condition on `super.name` says what it is after it, as one on any property does.
class Base {
  protected run?(): number;
  protected stop?(): number;
}
export class Derived extends Base {
  told(): number {
    if (super.run) {
      return super.run();
    }
    super.stop && super.run();
    return super.run();
  }
}

// `&&=` keeps what counts as false, never the array it had: the `[]` beside it holds nothing.
export function kept(list: number[] | undefined): void {
  (list &&= []).push(1);
}
export function filled(list: number[] | undefined): void {
  (list ||= []).push(1);
}
