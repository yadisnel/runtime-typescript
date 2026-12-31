// The cookies of a request and those of its answer.
import type { Ctx } from "rt:http";

export function GET(ctx: Ctx): Response {
  const { cookies } = ctx;
  const came = cookies.getAll().map(([name, value]) => `${name}=${value}`);
  cookies.set("theme", "dark blue");
  cookies.set("seen", "1", { path: "/cookies", httpOnly: false, sameSite: "strict" });
  cookies.delete("old");
  return ctx.text(`${came.join("|")} then ${cookies.get("theme")} ${cookies.get("old")}`);
}
