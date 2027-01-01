// A `let` that begins as an empty array, or without a type, keeps what it was given in a function made after its last
// assignment.
function outer(): () => number[] {
  let list = [];
  return () => {
    list.push(1);
    return [1, 2].map((one) => list.length + one + list.concat([2]).length);
  };
}

function inside(): string {
  let list = [];
  list.push(1);
  const read = (): number[] => list;
  list.push(2);
  return read().join();
}

function mixed(): string {
  let list = [];
  list.push(1);
  const add = (): number => {
    list.push("a");
    return list.length;
  };
  const before: number = list.length;
  return `${before} ${add()} ${list.length} ${list[0]}`;
}

function constant(): string {
  const list = [];
  const add = (text: string): void => {
    list.push(text);
  };
  add("b");
  list.push("c");
  return `${list.length} ${list.join("-")}`;
}

// The array takes elements of another type after the read, which only sees the ones of its own (JD-147).
function narrower(): string {
  const list = [];
  list.push(1);
  const numbers: number[] = list;
  list.push("a");
  const first = `${numbers.length} ${numbers[0]} ${list.map((value) => typeof value).join()}`;
  try {
    return `${first} ${numbers[1]}`;
  } catch (error) {
    return `${first} ${error instanceof TypeError}`;
  }
}

function again(): string {
  let list = [];
  list.push("a");
  list = [];
  list.push(1);
  const add = (): number[] => {
    list.push(2);
    return list;
  };
  return add().join();
}

function atOnce(): string {
  let list = [];
  list.push(1);
  (() => {
    list.push(2);
  })();
  const all: number[] = list;
  return all.join();
}

async function steps(): Promise<string> {
  let sequence = [];
  sequence.push(1);
  const later = Promise.resolve().then(() => {
    sequence.push(3);
    return sequence.join();
  });
  sequence.push(2);
  return later;
}

function samples(): string {
  const words = [1, 2, 3];
  let sample;
  sample = new Uint8Array(3);
  sample.findLast((_value, index) => {
    sample[index] = words[index] ?? 0;
    return false;
  });
  const first = `${sample.join()}`;
  sample = new Uint8Array(words);
  sample.findLast(() => {
    sample[2] = 7;
    return sample.length === 0;
  });
  const second = sample.join();
  sample = new Uint8Array(1);
  return `${first} ${second} ${sample.join()}`;
}

function assigned(): string {
  let held = [];
  held[0] = 1;
  const first = held.join();
  held = [];
  held[0] = "a";
  const second = held.join();
  held = [true, 2];
  return `${first} ${second} ${held.join()}`;
}

export async function run(): Promise<string> {
  const read = [outer()().join(), inside(), mixed(), constant(), narrower(), again(), atOnce()];
  return [...read, await steps(), samples(), assigned()].join("\n");
}
