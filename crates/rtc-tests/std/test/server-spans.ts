// The span of a request to the server of a test ends in the request, also when work goes on after its answer.

import { testServer } from "rt:test";
import { host } from "rt:test/host";
import { type Ctx, routed } from "rt:test/hosted";
import { trace } from "rt:trace";
import { tracing } from "rt:trace/span";
import "rt:trace/server";

export async function run(): Promise<string> {
  const lines: string[] = [];
  const goOn: (() => void)[] = [];
  tracing.isExported = true;
  tracing.export = ({ parentId }) => {
    lines.push(`a span without a parent: ${parentId === ""}`);
  };
  const answer = async (ctx: Ctx): Promise<Response> => {
    lines.push(`in the request: ${trace.current() !== undefined}`);
    ctx.waitUntil(new Promise<void>((resolve) => goOn.push(resolve)));
    return ctx.notFound();
  };
  const root = { route: 0, fixed: [], after: [], parameter: -1, rest: -1, scope: 0 };
  const routes = [{ pattern: "/", methods: ["GET"], scope: 0 }];
  host(() => routed({ hosts: [], tree: [root], routes }, answer, (_, __, inner) => inner()));
  const server = await testServer();
  await server.fetch("/");
  lines.push(`in the test: ${trace.current() !== undefined}`);
  await server.fetch("/");
  for (const go of goOn) {
    go();
  }
  await server.close();
  return lines.join("\n");
}
