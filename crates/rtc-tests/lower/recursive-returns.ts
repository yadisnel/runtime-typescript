// Functions without a return type that give functions which call them again.
function count(n: number) {
  return { n, next: () => count(n + 1) };
}
function flip(on: boolean) {
  return { on, label: on ? "on" : "off", other: () => flip(!on) };
}
function ping(n: number) {
  return { n, pong: () => pong(n * 2) };
}
function pong(n: number) {
  return { text: `p${n}`, ping: () => ping(n + 1) };
}
class Walker {
  constructor(readonly at: number) {}
  step(by: number) {
    const to = this.at + by;
    return { to, again: () => new Walker(to).step(by) };
  }
}
export function run(): string {
  const first = count(1);
  const third = first.next().next();
  const back = flip(true).other().other();
  const met = ping(3).pong().ping().pong();
  const walked = new Walker(5).step(2).again().again();
  return `${first.n} ${third.n} ${flip(true).other().label} ${back.label} ${met.text} ${walked.to}`;
}
