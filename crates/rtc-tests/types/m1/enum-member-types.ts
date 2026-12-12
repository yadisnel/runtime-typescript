enum Color {
  Red,
  Blue,
}
enum Mode {
  Read = "r",
  Write = "w",
}
const red: Color.Red = Color.Red;
const wrong: Color.Blue = Color.Red;
const missing: Color.Green = Color.Red;
const mode: Mode.Read | Mode.Write = Mode.Write;
const text: Mode.Read = "r";
function paint(c: Color.Red | Color.Blue): number {
  return c;
}
export { red, wrong, missing, mode, text, paint };
