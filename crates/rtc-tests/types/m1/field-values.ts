// The type of a field without an annotation is the one of its value.
function make(): { size: number } {
  return { size: 1 };
}
const start = 5;
let changing = "a";
class Fields {
  static total = start;
  static readonly fixed = start;
  static own = Fields.create();
  made = make();
  readonly literal = start;
  text = changing;
  size = this.made.size;
  #hidden = make().size;
  copies = [make(), make()];
  later = () => this.size;
  sum = 1 + start;
  either = start > 3 ? "x" : 2;
  map = [1, 2].map((n) => `${n}`);
  accessor held = make().size;
  own: Fields | null = null;
  static create() {
    return new Fields();
  }
  read(): number {
    const wrong: string = this.made.size;
    return this.size + this.#hidden + this.later() + this.sum + this.held + this.made.nothing;
  }
}
class Derived extends Fields {
  twice = this.size * 2;
  check(): string {
    return this.size;
  }
}
const fields = new Derived();
const a: string = fields.made.size;
const b: string = fields.literal;
const c: number = fields.text;
const d: string = fields.copies[0]!.size;
const e: string = fields.later();
const f: string = fields.either;
const h: string = Fields.total;
const i: string = Fields.own.size;
const j: string = fields.twice;
fields.literal = 5;
fields.size = "s";
export { a, b, c, d, e, f, h, i, j };
