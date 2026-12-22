function direct(): string {
  return inferred;
}
function annotated(): string {
  return noted;
}
function widened(): "a" {
  return letter;
}
function destructured(): string {
  return first;
}
function member(): string {
  return config.port;
}
function missing(): number {
  return config.none;
}
function called(): string {
  return twice(2);
}
function chained(): string {
  return third;
}
type Config = typeof config;
function typed(c: Config): string {
  return c.port;
}
class Box {
  size(): string {
    return inferred;
  }
  field: string = inferred;
}
const arrow = (): string => inferred;
function nested(): string {
  const inner = (): string => deep;
  const deep = 3;
  return inner();
}
function auto(): string {
  return plain;
}
function self1(): string {
  return loop();
}
const inferred = 1;
const noted: number = 1;
let letter = "a";
const { first } = { first: 1 };
const config = { port: 80 };
const twice = (n: number) => n * 2;
const second = inferred;
const third = second;
const loop = () => self1();
let plain;
plain = 1;
export { direct, annotated, widened, destructured, member, missing, called, chained, typed, Box, arrow, nested, auto, letter, self1 };
