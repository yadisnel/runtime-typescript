// milestone: M1
// Each value goes through the whole chain before the next one is read.
const log: string[] = [];
function* naturals(): Generator<number, void> {
  try {
    for (let n = 1; ; n++) {
      log.push(`n${n}`);
      yield n;
    }
  } finally {
    log.push("closed");
  }
}
const odd = naturals().filter((n) => n % 2 === 1).map((n) => {
  log.push(`m${n}`);
  return n * n;
});
console.log(odd.take(3).toArray().join(), log.join(" "));
console.log([1, 2, 3, 4].values().drop(1).flatMap((n) => [n, -n]).reduce((sum, n) => sum * 2 + n, 0));
console.log([1, 2, 3].values().some((n) => n > 2), [1, 2, 3].values().every((n) => n > 2), [5, 6].values().find((n) => n > 5));
console.log([1, 2, 3, 4].map((n) => n + 1).filter((n) => n % 2 === 0).map((n) => n * 10).join());
