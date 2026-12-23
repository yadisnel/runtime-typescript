import { BitSet } from "rt:collections";

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.code} ${error.message}` : "another error";
  }
}

function shown(set: BitSet): string {
  let out = "";
  for (const at of set) {
    out += `${at},`;
  }
  return `${set.count()}/${set.size}: ${out}`;
}

/** Compares a set with an array of booleans over operations that a generator of numbers chooses. */
function agrees(steps: number): boolean {
  const set = new BitSet();
  const model: boolean[] = [];
  const places: i64[] = [];
  for (let place: i64 = 0; place < 300; place += 1) {
    places.push(place);
    model.push(false);
  }
  let seed = 7;
  const next = (limit: number): number => {
    seed = (seed * 48271) % 2147483647;
    return seed % limit;
  };
  for (let step = 0; step < steps; step += 1) {
    const choice = next(4);
    const index = next(places.length);
    const place = places[index];
    if (place === undefined || set.get(place) !== model[index]) {
      return false;
    }
    if (choice === 0) {
      set.clear(place);
      model[index] = false;
    } else if (choice === 1) {
      set.flip(place);
      model[index] = model[index] === false;
    } else {
      set.set(place, choice === 2);
      model[index] = choice === 2;
    }
    if (step % 1000 === 0 && !isSame(set, model)) {
      return false;
    }
  }
  return isSame(set, model);
}

function isSame(set: BitSet, model: readonly boolean[]): boolean {
  const wanted: string[] = [];
  for (let index = 0; index < model.length; index += 1) {
    if (model[index] === true) {
      wanted.push(`${index},`);
    }
  }
  return shown(set) === `${wanted.length}/${set.size}: ${wanted.join("")}`;
}

export function run(): string {
  const lines: string[] = [];
  const set = new BitSet(10);
  lines.push(shown(set));
  for (const at of [0, 3, 31, 32, 62, 63, 64, 200] satisfies i64[]) {
    set.set(at);
  }
  lines.push(shown(set));
  lines.push(`${set.get(3)} ${set.get(4)} ${set.get(63)} ${set.get(200)} ${set.get(201)} ${set.get(-1)}`);
  set.set(3, false);
  set.flip(4);
  set.flip(63);
  set.flip(300);
  set.clear(0);
  set.clear(1000);
  lines.push(shown(set));
  const other = new BitSet();
  other.set(4);
  other.set(5);
  lines.push(shown(set.and(other)));
  lines.push(shown(set.or(other)));
  lines.push(set.ones().take(2).map((at) => `${at}`).toArray().join(" "));
  lines.push(shown(other.xor(set)));
  set.clear();
  lines.push(shown(set));
  lines.push(thrown(() => set.set(-1)));
  lines.push(thrown(() => set.flip(-2)));
  lines.push(thrown(() => new BitSet(-1).clear()));
  lines.push(`${agrees(100000)}`);
  return lines.join("\n");
}
