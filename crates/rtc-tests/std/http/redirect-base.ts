// Where the answers of a page send the browser under `routing.base_path`.
// @setting: routing.base_path=/app
// @filename: main.ts
import { Ctx } from "rt:http";
import { back } from "rt:back";

function backTo(referer: string): Response {
  return back(Ctx.of(new Request("https://a.example/_rt/fn/save?x=1", { headers: { referer } }), {}));
}

export function run(): string {
  const headers = { referer: "https://a.example/app/news?page=2" };
  const ctx = Ctx.of(new Request("https://a.example/news/1", { headers }), {});
  const answers = [
    ctx.redirect("/login?next=/a"),
    ctx.redirect("2"),
    ctx.redirect("https://a.example/other"),
    // The address of an asset has the base path already.
    ctx.redirect("/app/_a/prices.1.pdf"),
    // The browser says the whole path of its page.
    back(ctx),
    // A path may begin as the name of another site does.
    backTo("https://a.example//b.example/x"),
    backTo("https://b.example/x"),
  ];
  return answers.map((answer) => answer.headers.get("location") ?? "").join("\n");
}
// @filename: rt:back/mod.ts
export { back } from "../http/fn/redirect.ts";
