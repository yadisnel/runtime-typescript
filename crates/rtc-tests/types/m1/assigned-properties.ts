// An assignment to a property narrows the reads of it that follow, until its object or the property is assigned again.
class Holder {
  value: string | number = 1;
  #next?: Holder;
  other?: Holder;
  set(on: boolean): string {
    this.value = "a";
    const first: string = this.value;
    this.#next = new Holder();
    this.#next.value = 2;
    this.other = this.#next;
    const second: number = this.other.value;
    if (on) {
      this.value = 3;
    }
    const third: string = this.value;
    return first + second + third;
  }
}
let holder = new Holder();
holder.value = "b";
const text: string = holder.value;
holder = new Holder();
const lost: string = holder.value;
holder.other = new Holder();
const count: number = holder.other.value;
while (holder.value !== 4) {
  const seen: string = holder.value;
  holder.value = 5;
  const five: number = holder.value;
  console.log(seen, five);
}
const later = (): string => holder.value;
const wide: { a: string | undefined } = { a: "x" };
wide.a = undefined;
const gone: string = wide.a;
function closures(at: Holder, on: boolean): void {
  if (typeof at.value === "string") {
    const inside: string = at.value;
    const f = (): string => at.value;
    [1].forEach(() => {
      at.value = 2;
      const two: number = at.value;
      console.log(two);
    });
    const still: string = at.value;
    console.log(inside, f, still);
  }
  at.value = "s";
  if (on) {
    at = new Holder();
  }
  const either: string = at.value;
  if (on) {
    at.value = 1;
  } else {
    at.value = 2;
  }
  const both: number = at.value;
  console.log(either, both);
}
export { closures, text, lost, count, later, gone };
