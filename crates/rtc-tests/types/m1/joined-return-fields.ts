// A variable that takes the literals of a read-only field has the wide type when no annotation of the field says them.
declare const on: boolean;
const side = (l: boolean) => (l ? "left" : "right");
class Kept {
  readonly fixed = side(on);
  readonly plain = "a";
  readonly said: "a" | "b" = "a";
  readonly cast = "a" as const;
  static readonly one = side(on);
  readonly #own = side(on);
  readonly #kept: "a" | "b" = "a";
  get #way() { return side(on); }
  read() {
    let own = this.#own;
    own = "z";
    let same = this.#kept;
    same = "z";
    let way = this.#way;
    way = "z";
    let fixed = this.fixed;
    fixed = "z";
    return [own, same, way, fixed];
  }
}
class Below extends Kept {}
const kept = new Kept();
let fixed = kept.fixed;
fixed = "z";
let plain = kept.plain;
plain = "z";
let said = kept.said;
said = "z";
let cast = kept.cast;
cast = "z";
let one = Kept.one;
one = "z";
let below = new Below().fixed;
below = "z";
const told: "left" | "right" = kept.fixed;
const wrong: "left" = kept.fixed;
export { fixed, plain, said, cast, one, below, told, wrong };
