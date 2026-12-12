function early(): number {
  return Early.A;
  enum Early {
    A,
  }
}
function inlined(): number {
  return Inlined.A;
  const enum Inlined {
    A,
  }
}
const atTop = Late.B;
enum Late {
  B = 2,
}
function later(): number {
  return Late.B;
}
enum SelfRead {
  A = 1,
  B = SelfRead.A + 1,
  C = A + 1,
  D = D,
  E = SelfRead.F,
  F = SelfRead["F"],
  G = H,
  H = 2,
}
interface Keyed {
  [Later.Key]: number;
}
enum Later {
  Key = "key",
}
export { early, inlined, atTop, later, SelfRead };
export type { Keyed };
