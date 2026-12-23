// Patterns that take apart a value of a type parameter.
class Point {
  x = 1;
  y = 2;
  private hidden = 3;
  move(): void {
    void this.hidden;
  }
  copy(): void {
    const { ...all } = this;
    all.x.toFixed();
    all.hidden;
    all.move;
  }
}

function rest<T extends { id: number; title: string }>(whole: T): string {
  const { id, ...others } = whole;
  others.title.length;
  others.id;
  const none: null = others;
  const { ...every } = whole;
  const same: T = every;
  void [id, none, same];
  return others.title;
}

function points<T extends Point>(point: T): void {
  const { x, ...others } = point;
  others.y.toFixed();
  others.x;
  others.hidden;
  others.move;
  void x;
}

function pairs<T extends [string, number]>(pair: T): void {
  const [first, second, ...more] = pair;
  first.length;
  second.length;
  const none: null = more;
  const [, , third] = pair;
  void [none, third];
}

function lists<T extends string[] | [number]>(list: T): void {
  const [first, ...more] = list;
  const one: null = first;
  const many: null = more;
  void [one, many];
}

function frozen<T extends string[]>(list: Readonly<T>): void {
  const [first] = list;
  first.length;
  list[0].length;
  list.map((text) => text.length);
}

void [Point, rest, points, pairs, lists, frozen];
