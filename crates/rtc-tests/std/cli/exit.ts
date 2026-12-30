// `exit` ends the process at once with its code.
// @exits: 7

import { exit } from "rt:cli";

export function run(): string {
  setTimeout(() => console.log("a timer"), 0);
  try {
    exit(7);
  } finally {
    console.log("after the end");
  }
}
