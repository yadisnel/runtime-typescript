interface Shape {
  area(): number;
}
enum Shape {
  Round,
}

type Side = "left" | "right";
enum Side {
  Left,
}

class Robot {}
enum Robot {
  One,
}

const limit = 1;
enum limit {
  Low,
}

const enum Speed {
  Slow,
}
class Speed {}

enum Alone {
  Only,
}
interface Other {
  only: Alone;
}
const other: Other = { only: Alone.Only };
other.only;
