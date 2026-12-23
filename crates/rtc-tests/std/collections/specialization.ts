// @has: { items: array<str>, hashes: array<i64>, controls: array<u64>, places: array<i64>, free: i64, secret: f64, held: array<i64> }
// @has: { items: array<i8>, room: i64 }
// @has: { front: array<i1>, back: array<i1> }
// @has: { items: array<f32>, compare: closure<(f32, f32) -> i32> }
import { BinaryHeap, Deque, HashMap, Vec } from "rt:collections";

/** Each structure keeps its elements as their type is held: the lines above are of the code of this program. */
export function run(): string {
  const visits = new HashMap<string, i64>();
  const least: i64 = -9223372036854775808;
  visits.set("/a", least);
  visits.update("/b", (n = 0) => n + 1);
  const sizes = Vec.from<u8>([1, 255]);
  const flags = new Deque<boolean>();
  flags.pushBack(true);
  const ratios = new BinaryHeap<f32>();
  ratios.push(0.5);
  return `${visits.get("/a")} ${visits.get("/b")} ${sizes.at(1)} ${flags.get(0)} ${ratios.peek()}`;
}
