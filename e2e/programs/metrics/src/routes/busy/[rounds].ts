import type { Ctx } from "rt:http";

/** Something that takes the CPU, whose name a profile has. */
function mixedDigits(rounds: number): number {
  let mixed = 0;
  for (let round = 0; round < rounds; round += 1) {
    mixed = (mixed * 31 + round) % 1_000_003;
  }
  return mixed;
}

export function GET(ctx: Ctx<{ rounds: string }>): Response {
  return ctx.text(`${mixedDigits(Number(ctx.params.rounds))}`);
}
