const PREFIX = "p";

enum Word {
  A = "a" + "b",
  B = `${PREFIX}-c`,
  C = A,
  D = 1 << 3,
  E,
}

const text: string = Word.A;
const wrong: number = Word.B;
const same: string = Word.C;
const eight: 8 = Word.D;
const nine: 8 = Word.E;
const name: string | undefined = Word[8];

enum Words {
  A = "a",
}
const none = Words[0];
const typed: number = 4;
enum Late {
  A = typed,
}
const four: 4 = Late.A;
export { four, text, wrong, same, eight, nine, name, none };
