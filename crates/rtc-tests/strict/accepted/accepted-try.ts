// milestone: M1
class NotFound extends Error {
  constructor(readonly key: string) {
    super(`missing ${key}`);
    this.name = "NotFound";
  }
}

function lookup(map: Map<string, number>, key: string): number {
  const value = map.get(key);
  if (value === undefined) {
    throw new NotFound(key);
  }
  return value;
}

function main(): void {
  const map = new Map([["a", 1]]);
  const log: string[] = [];
  for (const key of ["a", "b"]) {
    try {
      log.push(`found ${lookup(map, key)}`);
    } catch (e) {
      if (e instanceof NotFound) {
        log.push(`${e.name}: ${e.key}`);
      } else {
        throw e;
      }
    } finally {
      log.push(`after ${key}`);
    }
  }
  console.log(log.join("; "));
}

main();
