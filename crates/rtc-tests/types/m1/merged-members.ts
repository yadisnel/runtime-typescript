// The members of declarations that merge must be of one kind and have the same modifiers.
interface Book {
  title(): string;
  pages: number;
  print(): void;
  year?: number;
}
interface Book {
  title: string; // It is a method above.
  pages(): number; // It is a property above.
  print(): void;
  year: number; // It may be missing above.
}
class Shelf {
  private size = 1;
  readonly width = 2;
  depth = 3;
  open(): void {}
}
interface Shelf {
  size: number; // It is private in the class.
  width: number; // It is readonly in the class.
  depth: number;
  open(): void;
}
const enum Level {}
function Level() {} // An enum merges with no function.
export type { Book };
export { Level, Shelf };
