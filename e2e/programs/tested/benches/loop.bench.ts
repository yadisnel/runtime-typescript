import { bench } from "rt:test";

const TURNS = 1_000;

bench("a loop", (b) =>
  b.iter(() => {
    let sum = 0;
    for (let turn = 0; turn < TURNS; turn++) {
      sum = (sum * 31 + turn) % 65_521;
    }
    return sum;
  }));
