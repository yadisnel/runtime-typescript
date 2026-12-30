import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";

export async function loader(ctx: Ctx<{ member: string }>): Promise<string> {
  await Promise.resolve();
  return ctx.params.member.toUpperCase();
}

export default function Member({ data }: { data: string }): JSX.Element {
  return <p>{data}</p>;
}
