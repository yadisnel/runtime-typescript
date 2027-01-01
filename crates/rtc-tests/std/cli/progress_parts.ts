// Each percentage is the whole part of the real one: 29 of 100 is 29 %, though 0.29 times 100 is under 29.
// @exits: 0

import { exit, progress } from "rt:cli";

export function run(): string {
  for (let done: i64 = 0; done <= 100; done += 1) {
    const bar = progress.bar({ total: 100 });
    bar.update(done);
    bar.finish();
  }
  return exit();
}
