// An enum: its members where they are read, its object, and the name of a member by its value.
enum Level {
  Low,
  High = 5,
  Top,
}

enum Word {
  A = "a" + "b",
  B = `c${1}`,
  C = A,
}

const enum Flag {
  None = 0,
  Read = 1 << 0,
  Write = 1 << 1,
  Both = Read | Write,
}

function size(text: string): number {
  return text.length;
}

enum Mixed {
  Low = -1,
  Text = "t",
  Size = size("four"),
  Next = Size * 2,
}

function label(level: Level): string {
  switch (level) {
    case Level.Low:
      return "low";
    case Level.High:
      return "high";
    default:
      return Level[level] ?? "none";
  }
}

function named(of: typeof Word, key: "A" | "B"): string {
  return of[key];
}

export function run(): string {
  enum Inner {
    X = 1,
    Y,
  }
  let out = `${Level.Low} ${Level.High} ${Level.Top} ${Word.A} ${Word.B} ${Word.C}`;
  out += ` ${Flag.Both} ${Flag["Write"]} ${label(Level.Low)} ${label(Level.Top)}`;
  const at: number = out.length;
  out += ` ${Level[0]} ${Level[at]} ${Level["High"]} ${Mixed.Size} ${Mixed.Next} ${Mixed[8]} ${Mixed[-1]}`;
  out += ` ${named(Word, "B")} ${Inner.Y} ${Inner[1]}`;
  out += ` ${Object.keys(Level).join()} ${Object.values(Word).join()} ${Object.keys(Inner).join()}`;
  return out;
}
