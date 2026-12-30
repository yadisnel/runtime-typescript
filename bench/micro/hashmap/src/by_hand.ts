import { HashMap } from "rt:collections";

/**
 * The map that `HashMap<string, i64>` is measured against. `specialize.py` writes this module in the copy of the project
 * that `run.sh` builds.
 */
export function stringMap(): HashMap<string, i64> {
  throw new Error("bench/micro/run.sh hashmap builds this program");
}
