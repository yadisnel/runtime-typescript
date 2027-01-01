import { db } from "rt:sql";
async function save(n: number): Promise<number> {
  return n;
}
export async function run(ready: boolean): Promise<void> {
  await save(1); // finds lint::floating-promise
  await save(2).then((n) => n + 1); // finds lint::floating-promise
  await save(3); // finds lint::floating-promise
  await (ready && save(4)); // finds lint::floating-promise
  await (save(5)); // finds lint::floating-promise
  await db.sql`select 1`; // finds lint::floating-promise
}
export function later(): void {
  save(6); // finds lint::floating-promise
  save(8).catch(String).then((n) => n); // finds lint::floating-promise
  save(9).finally(() => 0); // finds lint::floating-promise
}
await save(7); // finds lint::floating-promise
