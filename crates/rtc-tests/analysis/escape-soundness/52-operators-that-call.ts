// An operator that reads a place and writes it calls the getter and the setter of the place, and one that makes a text
// calls the method of the object: any of them may keep its object.
const kept: object[] = [];
class Reader {
  get n(): number {
    kept.push(this);
    return 1;
  }
  set n(_value: number) {}
}
class Writer {
  get m(): number {
    return 1;
  }
  set m(_value: number) {
    kept.push(this);
  }
}
class Shown {
  toString(): string {
    kept.push(this);
    return "shown";
  }
}
// The server calls it for each request.
export function fetch(): string {
  const added = new Reader();
  added.n += 1;
  const stepped = new Writer();
  stepped.m++;
  const shown = new Shown();
  let text = "";
  text += shown;
  return text;
}
