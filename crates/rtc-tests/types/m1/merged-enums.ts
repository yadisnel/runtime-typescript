enum Level {
  Low = 1,
}
enum Level {
  Mid = 2,
  High = Low,
}
const low: Level = Level.Low;
const high = Level.High;
const none = Level.None;
enum Open {
  A,
}
enum Open {
  B,
}
enum Open {
  C = 1,
}
const enum Fixed {
  A = 1,
}
enum Fixed {
  B = 2,
}
enum Mixed {
  A,
}
interface Mixed {
  b: number;
}
const enum Unit {
  Cm = 1.5,
  Name = "name",
}
const shown = Unit.Cm.toFixed(1) + Unit.Name.toUpperCase() + Unit.Cm.toExponential();
const big = 10n.toString(2) + 10n.toLocaleString("en") + true.valueOf();
const made = new BigInt(1);
const wrapped: bigint = BigInt.asIntN(8, BigInt("10"));
export { low, high, none, Open, Fixed, shown, big, made, wrapped };
