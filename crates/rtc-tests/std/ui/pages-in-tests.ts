// @std: ui/page, web/context, test/runner
// @arg: a.test.ts
// @arg: 0
// @exits: 0
// A page whose metadata come in time leaves no timer in the test that opens it.
// @filename: main.ts
import { Ctx } from "rt:http";
import { expect, test } from "rt:test";
import { file, main } from "rt:test/runner";
import { described } from "./app.tsx";

function register(): void {
  file("a.test.ts");
  test("opens a page", async () => {
    const answer = await described(Ctx.of(new Request("https://a.example/"), {}));
    const text = await answer.text();
    expect(text.includes("<title>Mine</title>")).toBe(true);
  });
}

export async function run(): Promise<string> {
  register();
  await main();
  return "";
}
// @filename: app.tsx
import type { Ctx, Metadata } from "rt:http";
import type { JSX } from "rt:ui";
import { drawn, generated, Shown } from "rt:ui/page";

function Home(): JSX.Element {
  return <h1>Home</h1>;
}

export function described(ctx: Ctx): Promise<Response> {
  const metadata = async (): Promise<Metadata> => ({ title: "Mine" });
  return drawn(ctx, () => <Shown component={Home} props={{ ctx }} />, [
    (parent) => generated(ctx, metadata, [], [], parent),
  ]);
}
