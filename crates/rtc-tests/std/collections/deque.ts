import { Deque } from "rt:collections";

function shown<T>(items: Deque<T>): string {
  const out: string[] = [];
  for (const item of items) {
    out.push(`${item}`);
  }
  return `${items.length}: ${out.join(" ")}`;
}

/** Compares a deque with an array over operations that a generator of numbers chooses. */
function agrees(steps: number): boolean {
  const items = new Deque<number>();
  let model: number[] = [];
  let seed = 7;
  for (let step = 0; step < steps; step += 1) {
    seed = (seed * 48271) % 2147483647;
    const choice = seed % 7;
    if (choice < 2) {
      items.pushBack(step);
      model.push(step);
    } else if (choice < 4) {
      items.pushFront(step);
      model = [step, ...model];
    } else if (choice < 6) {
      const back = choice === 4;
      const wanted = back ? model[model.length - 1] : model[0];
      if ((back ? items.peekBack() : items.peekFront()) !== wanted) {
        return false;
      }
      if ((back ? items.popBack() : items.popFront()) !== wanted) {
        return false;
      }
      model = back ? model.slice(0, -1) : model.slice(1);
    } else if (shown(items) !== `${model.length}: ${model.join(" ")}`) {
      return false;
    }
  }
  return true;
}

export function run(): string {
  const lines: string[] = [];
  const words = new Deque<string>(2);
  lines.push(`${words.popBack()} ${words.popFront()} ${words.peekBack()} ${words.peekFront()}`);
  for (const word of ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]) {
    words.pushBack(word);
    words.pushFront(word.toUpperCase());
  }
  lines.push(shown(words));
  lines.push(`${words.get(0)} ${words.get(19)} ${words.get(20)} ${words.get(-1)}`);
  words.clear();
  lines.push(shown(words));
  const holes = new Deque<number | undefined>();
  holes.pushBack(undefined);
  holes.pushBack(1);
  lines.push(shown(holes));
  lines.push(`${agrees(2000)}`);
  return lines.join("\n");
}
