import type { Ctx } from "rt:http";
async function save(n: number): Promise<number> {
  return n;
}
export async function run(ctx: Ctx): Promise<number> {
  await save(1);
  const kept = save(2);
  let last: Promise<number>;
  last = save(3);
  ctx.waitUntil(save(4));
  await Promise.all([kept, last]);
  return save(5);
}
export const give = (): Promise<number> => save(6);
