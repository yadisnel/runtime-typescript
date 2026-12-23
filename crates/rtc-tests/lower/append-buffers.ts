// Strings that a loop only appends to, built in a buffer, and what can be seen of them.
type Kept = { text: string };

function joined(values: number[]): string {
  let out = "[";
  for (let i = 0; i < values.length; i++) {
    if (i > 0) {
      out += ",";
    }
    out = out + values[i] + (i % 2 === 0) + "é";
  }
  return out + "]";
}

function kept(count: number): Kept[] {
  const all: Kept[] = [];
  let text = "";
  for (let round = 0; round < count; round++) {
    // The loop inside builds it; the string of each round stays as it was.
    for (const part of ["a", "b"]) {
      text += part;
    }
    all.push({ text });
  }
  return all;
}

function fromInit(words: string[]): string {
  let text = "old";
  for (text = "new"; words.length > 0; words.pop()) {
    text += words.length;
  }
  let other = "x";
  for (const c of (other = "y", words.concat("z"))) {
    other += c;
  }
  return text + other;
}

function jumps(): string {
  let log = "";
  let count = 0;
  outer: while (true) {
    count++;
    let text = "t";
    do {
      text += count;
      if (count < 3) {
        break;
      }
      for (const c of "xyz") {
        log += c;
        if (c === "y") {
          break outer;
        }
      }
    } while (text !== "");
    log += "|";
  }
  return `${log} ${count}`;
}

function early(values: number[]): string {
  let text = "";
  try {
    for (const value of values) {
      text += value;
      if (value === 2) {
        return "early";
      }
    }
  } finally {
    seen.push(text);
  }
  return text;
}

const seen: string[] = [];

function fails(at: number): string {
  if (at === 2) {
    throw new Error("two");
  }
  return `<${at}>`;
}

function caught(): string {
  let text = "";
  try {
    for (let i = 0; i < 4; i++) {
      // The error of the second call leaves the text without that of the first.
      text = text + i + fails(i);
    }
  } catch {
    text += "!";
  }
  let inside = "";
  for (let i = 0; i < 4; i++) {
    try {
      inside = inside + i + fails(i);
    } catch {
      inside += "?";
    }
  }
  return `${text} ${inside}`;
}

// Each loop reads its string, so what it sees has every append made until then.
function read(): string {
  const views: string[] = [];
  let own = "";
  for (let i = 0; i < 3; i++) {
    own += i;
    views.push(own);
  }
  let twice = "a";
  for (let i = 0; i < 3; i++) {
    twice += twice.length + twice;
  }
  let shared = "";
  const look = (): number => views.push(shared);
  for (let i = 0; i < 3; i++) {
    shared += `${i}${look()}`;
  }
  let tested = "";
  while (tested.length < 4) {
    tested += "ab";
  }
  let inner = "";
  for (let i = 0; i < 2; i++) {
    for (let j = 0; j < 2; j++) {
      inner += j;
    }
    views.push(inner);
    inner += "/";
  }
  return [views.join(), twice, shared, tested, inner].join(" ");
}

// Strings that end just before, at and after the 128 bytes where a buffer takes over, and that a loop starts from.
function lengths(): string {
  const ends: string[] = [];
  for (const count of [126, 127, 128, 129, 300]) {
    let text = "";
    for (let i = 0; i < count; i++) {
      text += i % 10;
    }
    const before = text;
    for (let i = 0; i < 2; i++) {
      text += "é";
    }
    ends.push(`${before.length}:${before[before.length - 1]}:${text.length}:${text[text.length - 3]}${text[text.length - 1]}`);
  }
  return ends.join();
}

async function waited(): Promise<string> {
  let text = "";
  for (let i = 0; i < 3; i++) {
    text += await Promise.resolve(`${i};`);
  }
  return text;
}

export async function run(): Promise<string> {
  const lines = [joined([1, 2.5, 3]), kept(3).map((k) => k.text).join(), fromInit(["p", "q"]), jumps()];
  lines.push(early([1, 3]), early([1, 2, 3]), seen.join(), caught(), read(), lengths(), await waited());
  return lines.join(" | ");
}
