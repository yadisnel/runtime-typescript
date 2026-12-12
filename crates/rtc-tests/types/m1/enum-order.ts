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
export { early, inlined, atTop, later };
