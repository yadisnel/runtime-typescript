// `ctx.stream` (033 FR-009): the sources that it takes. How the bytes go to a client, `crates/rt-std-http` proves.
import { Bytes } from "rt:bytes";
import { Ctx } from "rt:http";

async function* events(log: string[]): AsyncGenerator<string | Bytes> {
  try {
    yield "data: ñ\n\n";
    yield Bytes.from(new Uint8Array([255, 0, 254]));
    yield "";
    yield "end";
  } finally {
    log.push("the source has ended");
  }
}

async function* broken(): AsyncGenerator<string> {
  yield "a";
  throw new RangeError("no more");
}

async function failure(response: Response): Promise<string> {
  try {
    return await response.text();
  } catch (error) {
    return error instanceof RangeError ? error.message : "another";
  }
}

function refused(make: () => Response): string {
  try {
    return `${make().status}`;
  } catch (error) {
    return error instanceof Error ? `${error.code}` : "another";
  }
}

export async function run(): Promise<string> {
  const ctx = Ctx.of(new Request("https://a.example/"), {});
  const log: string[] = [];
  const mixed = ctx.stream(events(log), { status: 201, headers: [["content-type", "text/event-stream"]] });
  log.push(`${mixed.status} ${mixed.headers.get("content-type")}`);
  log.push((await mixed.bytes()).toHex());

  const bytes = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(new Uint8Array([104, 105]));
      controller.close();
    },
  });
  const whole = ctx.stream(bytes);
  log.push(`${whole.status} ${whole.headers.get("content-type")} ${await whole.text()}`);

  // Nobody reads the rest, and the source knows it.
  const reader = ctx.stream(events(log)).body?.getReader();
  const first = await reader?.read();
  log.push(`${first?.value?.length}`);
  await reader?.cancel();

  log.push(await failure(ctx.stream(broken())));

  const texts = new ReadableStream<string>({
    start(controller) {
      controller.enqueue("ñ");
      controller.close();
    },
  });
  log.push(await ctx.stream(texts).text());
  log.push(refused(() => ctx.stream(texts)));
  const held = new ReadableStream<string>();
  held.getReader();
  log.push(refused(() => ctx.stream(held)));
  return log.join("\n");
}
