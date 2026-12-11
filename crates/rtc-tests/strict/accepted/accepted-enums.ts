// milestone: M0
enum Color {
  Red,
  Green = 5,
  Blue,
}

enum Mode {
  Read = "read",
  Write = "write",
}

const enum Flag {
  None = 0,
  A = 1 << 0,
  B = 1 << 1,
}

function main(): void {
  console.log(Color.Red, Color.Green, Color.Blue);
  console.log(Color[5], Color[Color.Blue]);
  console.log(Mode.Read, Mode.Write);
  const flags = Flag.A | Flag.B;
  console.log(flags, (flags & Flag.B) !== Flag.None);
}

main();
