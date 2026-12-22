// A key of a literal that an object lacks, read through `this`, a union or an instance.
class Point {
  x = 1;
  static origin = 0;
  static "the unit" = 1;
  fill(): void {
    this["y"] = 1;
    this["x"] = 2;
    this["z"];
  }
}
new Point()["w"];
new Point()["origin"];
new Point()["the unit"];
class Counted {
  static total = 1;
}
new Counted()["total"];
new Counted()["none"];
declare const either: Point | { x: 1 };
either["w"];
either["x"].toFixed();

// What a class with a member named by a union has is not all known.
declare const name: "f" | "g";
class Late {
  [name](): number {
    return 1;
  }
}
new Late()["h"];
