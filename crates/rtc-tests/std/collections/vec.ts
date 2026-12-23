import { Vec } from "rt:collections";

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.code} ${error.message}` : "another error";
  }
}

function listOf<T>(items: readonly T[]): Vec<T> {
  const out = new Vec<T>();
  for (const item of items) {
    out.push(item);
  }
  return out;
}

function shown<T>(items: Vec<T>): string {
  const out: string[] = [];
  for (const item of items) {
    out.push(`${item}`);
  }
  return `${items.length}/${items.capacity}: ${out.join(" ")}`;
}

function changes(lines: string[]): void {
  const words = listOf(["b", "c", "d"]);
  words.insert(0, "a");
  words.insert(4, "e");
  words.insert(2, "x");
  lines.push(shown(words));
  lines.push(`${words.get(0)} ${words.get(6)} ${words.get(-1)} ${words.at(5)}`);
  words.set(2, "y");
  lines.push(`${words.remove(2)} ${words.swapRemove(0)} ${words.pop()}`);
  lines.push(shown(words));
  words.reverse();
  lines.push(`${shown(words)} ${words.contains("c")} ${words.indexOf("b")} ${words.indexOf("z")}`);
  words.reserve(7);
  words.extend(listOf(["m", "n"]));
  lines.push(shown(words));
  words.shrinkToFit();
  lines.push(shown(words));
  words.truncate(9);
  words.truncate(1);
  lines.push(shown(words));
  words.clear();
  lines.push(`${shown(words)} ${words.pop()}`);
  lines.push(thrown(() => words.at(0)));
}

/** The most elements that the comparison with an array keeps. */
const MOST = 100;

function isSame(items: Vec<number>, model: readonly number[]): boolean {
  let at = 0;
  for (const item of items) {
    if (model[at] !== item) {
      return false;
    }
    at += 1;
  }
  return at === model.length && items.capacity >= items.length;
}

/** Compares a list with an array over operations that a generator of numbers chooses. */
function agrees(steps: number): boolean {
  const items = new Vec<number>();
  const model: number[] = [];
  let seed = 7;
  const next = (limit: number): number => {
    seed = (seed * 48271) % 2147483647;
    return seed % limit;
  };
  for (let step = 0; step < steps; step += 1) {
    const choice = next(6);
    // The same place as an index of the list and as one of the array.
    let place: i64 = 0;
    let index = 0;
    for (const end = next(model.length + 1); index < end; index += 1) {
      place += 1;
    }
    const isInside = index < model.length;
    if (choice === 0) {
      items.push(step);
      model.push(step);
    } else if (choice === 1 || (choice === 2 && !isInside)) {
      items.insert(place, step);
      model.splice(index, 0, step);
    } else if (choice === 2) {
      items.set(place, step);
      model[index] = step;
    } else if (choice === 3 && isInside) {
      if (items.remove(place) !== model.splice(index, 1)[0]) {
        return false;
      }
    } else if (choice === 4 && isInside) {
      const last = model.pop();
      const wanted = index < model.length ? model[index] : last;
      if (index < model.length && last !== undefined) {
        model[index] = last;
      }
      if (items.swapRemove(place) !== wanted) {
        return false;
      }
    } else if (items.pop() !== model.pop()) {
      return false;
    }
    if (model.length > MOST) {
      items.truncate(place);
      model.length = index;
    }
    if (step % 100 === 0 && !isSame(items, model)) {
      return false;
    }
  }
  return isSame(items, model);
}

export function run(): string {
  const lines: string[] = [];
  changes(lines);
  const numbers = Vec.withCapacity<number>(6);
  numbers.extend(listOf([1, 1, 2, NaN, NaN, 3, 1]));
  lines.push(`${numbers.contains(NaN)} ${numbers.indexOf(NaN)}`);
  numbers.dedup();
  lines.push(shown(numbers));
  numbers.retain((n) => n < 3);
  lines.push(shown(numbers));
  lines.push(shown(numbers.map((n, i) => `${n}@${i}`)));
  lines.push(shown(numbers.filter((n, i) => n === 1 && i > 0)));
  let total = 0;
  numbers.forEach((n) => {
    total += n;
  });
  lines.push(`${total} ${numbers.toArray().join("-")} ${shown(numbers.slice(1))} ${shown(numbers.slice(-3, 2))}`);
  lines.push(shown(numbers.slice(5, 1)));
  const holes = Vec.from(listOf<number | undefined>([undefined, 1, undefined]));
  lines.push(`${shown(holes)} ${holes.indexOf(undefined)} ${holes.pop()} ${holes.length}`);
  lines.push(thrown(() => numbers.set(3, 1)));
  lines.push(thrown(() => numbers.insert(4, 1)));
  lines.push(thrown(() => numbers.remove(-1)));
  lines.push(thrown(() => numbers.truncate(-1)));
  lines.push(thrown(() => numbers.reserve(-1)));
  lines.push(`${agrees(100000)}`);
  return lines.join("\n");
}
