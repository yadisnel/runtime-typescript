import { Deque } from "rt:collections";

function shown<T>(items: Deque<T>): string {
  const out: string[] = [];
  for (const item of items) {
    out.push(`${item}`);
  }
  return `${items.length}: ${out.join(" ")}`;
}

/** Whether a deque holds the numbers of `model` between two places. */
function isSame(items: Deque<number>, model: readonly number[], first: number, end: number): boolean {
  let at = first;
  for (const item of items) {
    if (at >= end || model[at] !== item) {
      return false;
    }
    at += 1;
  }
  return at === end;
}

/** Compares a deque with a part of an array over operations that a generator of numbers chooses. */
function agrees(steps: number): boolean {
  const items = new Deque<number>();
  const model: number[] = [];
  for (let i = 0; i < 2 * steps; i += 1) {
    model.push(0);
  }
  let first = steps;
  let end = steps;
  let seed = 7;
  for (let step = 0; step < steps; step += 1) {
    seed = (seed * 48271) % 2147483647;
    const choice = seed % 4;
    if (choice === 0) {
      items.pushBack(step);
      model[end] = step;
      end += 1;
    } else if (choice === 1) {
      items.pushFront(step);
      first -= 1;
      model[first] = step;
    } else if (choice === 2) {
      const wanted = first < end ? model[end - 1] : undefined;
      if (items.peekBack() !== wanted || items.popBack() !== wanted) {
        return false;
      }
      end = first < end ? end - 1 : end;
    } else {
      const wanted = first < end ? model[first] : undefined;
      if (items.peekFront() !== wanted || items.popFront() !== wanted) {
        return false;
      }
      first = first < end ? first + 1 : first;
    }
    if (step % 1000 === 0 && !isSame(items, model, first, end)) {
      return false;
    }
  }
  return isSame(items, model, first, end);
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
  lines.push(`${agrees(100000)}`);
  return lines.join("\n");
}
