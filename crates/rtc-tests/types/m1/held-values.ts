// A `!` on a variable that holds nothing gives its declared type; a static member has no type parameters.
let value: string | null | undefined;
value = null;
value!.length;
value!.size;
value = "a";
value!.length;

export class Box<T> {
  static read = ((item: T) => item)(null);
  static make(): T {
    return 1;
  }
}
declare const table: { x: number };
declare const missing: Unknown;
table[missing];
