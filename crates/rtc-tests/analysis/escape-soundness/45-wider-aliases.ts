// An object gets where a type says another class through an alias of a wider type. What is stored
// there is followed, and so is what is read from there.
interface Box {
  n: number;
}
class Told {
  at: Box;
  code = 1;
  constructor(at: Box) {
    this.at = at;
  }
  totalWith(v: Box): number {
    return v.n + this.code;
  }
}
class Kept {
  at: Box;
  name = "k";
  constructor(at: Box) {
    this.at = at;
  }
}
interface Of {
  d: Told;
}
const module: Of = { d: new Told({ n: 1 }) };
const boxes: Box[] = [];
function widen(of: { d: Told | Kept }, value: Kept): void {
  of.d = value;
}
function totalOf(of: Of): number {
  return of.d.totalWith({ n: 5 });
}

export function fetch(): number {
  widen(module, new Kept({ n: 2 }));

  const own: Of = { d: new Told({ n: 1 }) };
  widen(own, new Kept({ n: 3 }));

  const read: Of = { d: new Told({ n: 1 }) };
  widen(read, new Kept({ n: 4 }));
  boxes.push(read.d.at);

  return totalOf(module) + totalOf(own);
}
