// A static member read by its name between brackets has its type, a private one too.
class Box<T> {
  static readonly size = 3;
  private constructor(readonly value: T) {}
  private static made<T>(value: T): Box<T> { return new Box<T>(value); }
}
const size: string = Box["size"];
const first: boolean = Box["made"]("a").value;
const second: boolean = Box["made"]<string>("a").value;
const wrong = Box["made"]<number>("a");
declare const which: "size" | "prototype";
const either: string = Box[which];
console.log(size, first, second, wrong, either);
export {};
