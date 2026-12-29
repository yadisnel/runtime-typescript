// The work after the answer, the signal and the time of a request (033 FR-001, FR-009). These requests are of no server, so
// nobody leaves them and no time ends them.
import { Ctx, requestTimeout } from "rt:http";
import { Duration } from "rt:time";
import { through } from "rt:web/middleware";

function context(): Ctx {
  return Ctx.of(new Request("https://a.example/"), {});
}

function refused(duration: Duration): string {
  try {
    requestTimeout(duration);
    return "taken";
  } catch (error) {
    return error instanceof RangeError ? error.message : "another";
  }
}

async function worked(): Promise<string> {
  const order: string[] = [];
  const over = Promise.withResolvers<void>();
  const ctx = context();
  ctx.waitUntil((async () => {
    order.push("work begins");
    await Promise.resolve();
    order.push("work ends");
    over.resolve();
  })());
  order.push("answer");
  await over.promise;
  return order.join(", ");
}

export async function run(): Promise<string> {
  const ctx = context();
  const { signal } = ctx;
  await Promise.resolve();
  const steps = [Duration.nanos(1), Duration.seconds(40)].map(requestTimeout);
  const answer = await through(ctx, steps, async () => new Response("ok"));
  return [
    `signal: ${signal.aborted} ${signal.reason === undefined} ${ctx.signal === signal}`,
    await worked(),
    `timeout: ${await answer.text()}`,
    refused(Duration.nanos(0)),
    refused(Duration.seconds(-1)),
  ].join("\n");
}
