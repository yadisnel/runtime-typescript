// The context that a route without parameters gets from the router (033 FR-005): its parameters and its values are empty.
import { Ctx } from "rt:http";
import { called } from "rt:web/router";

export async function run(): Promise<string> {
  const ctx = Ctx.of(new Request("https://a.example/books"), {});
  const answer = await called(
    ctx,
    ({ params, state, method }) =>
      new Response(`${method} ${Object.keys(params).length} ${Object.keys(state).length}`),
    [],
    [],
  );
  return await answer.text();
}
