// What a method gives as an `IteratorObject` is iterable and has the helpers; an `Iterator` alone has neither.
class Count extends Iterator<number> {
  private at = 0;
  constructor(private readonly most: number) {
    super();
  }
  next(): IteratorResult<number> {
    this.at += 1;
    return this.at > this.most ? { done: true, value: undefined } : { done: false, value: this.at };
  }
}
const counted: IteratorObject<number> = new Count(3);
for (const one of counted) { const wrong: string = one; console.log(wrong); }
const spread: string[] = [...counted];
const mapped: number[] = counted.map((one) => `${one}`).toArray();
const step = counted.next();
if (!step.done) { const wrong: string = step.value; console.log(wrong); } else { const wrong: string = step.value; console.log(wrong); }
const plain: Iterator<number> = counted;
for (const one of plain) { console.log(one); }
const listed = [...plain];
plain.map((one) => one);
console.log(spread, mapped, listed);
export {};
