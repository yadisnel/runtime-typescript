import { HashMap } from "rt:collections";
import { trace } from "rt:trace";

const lines: string[] = [];

/** The parts of the header of the span of the running code. */
function parts(): string[] {
  const headers = new Headers();
  trace.inject(headers);
  return (headers.get("traceparent") ?? "").split("-");
}

async function nested(): Promise<void> {
  lines.push(`outside ${trace.current() === undefined} ${parts().length}`);
  const given = await trace.span("outer", async (outer) => {
    const [version, id, own, flags] = parts();
    lines.push(`outer ${trace.current() === outer} ${version} ${id?.length} ${own?.length} ${flags}`);
    await Promise.resolve();
    lines.push(`after await ${trace.current() === outer}`);
    const inner = trace.span("inner", async (span) => {
      await new Promise<void>((done) => { setTimeout(done, 5); });
      const [, same, other] = parts();
      lines.push(`inner ${trace.current() === span} ${same === id} ${other !== own}`);
      return 1;
    });
    lines.push(`beside ${trace.current() === outer}`);
    const both = await Promise.all([inner, trace.span("other", async () => 2)]);
    lines.push(`joined ${trace.current() === outer}`);
    return both.join(" ");
  }, { kind: "server", attributes: new HashMap([["a", 1]]) });
  lines.push(`ended ${given} ${trace.current() === undefined}`);
}

/** What goes on after its span has ended has no span, also while another one runs. */
async function late(): Promise<void> {
  const left: Promise<boolean>[] = [];
  for (const name of ["first", "second", "third"]) {
    const isOwn = await trace.span(name, async (span) => {
      await Promise.all(left);
      left.push(waited());
      return trace.current() === span;
    });
    lines.push(`${name} ${isOwn}`);
  }
  lines.push(`late ${(await Promise.all(left)).join(" ")}`);
}

async function waited(): Promise<boolean> {
  await new Promise<void>((done) => { setTimeout(done, 5); });
  return trace.current() === undefined;
}

async function failures(): Promise<void> {
  try {
    await trace.span("fails", async () => {
      throw new TypeError("no");
    });
  } catch (error) {
    lines.push(`fails ${error instanceof TypeError} ${trace.current() === undefined}`);
  }
}

function headers(): void {
  const good = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
  const extracted = trace.extract(new Headers({ traceparent: good, tracestate: "a=1" }));
  lines.push(`extract ${extracted?.traceId} ${extracted?.spanId}`);
  const wrong = [
    "",
    good.toUpperCase(),
    `${good}-more`,
    good.replace("00-", "ff-"),
    "00-00000000000000000000000000000000-b7ad6b7169203331-01",
    "00-0af7651916cd43dd8448eb211c80319c-0000000000000000-01",
  ];
  lines.push(`wrong ${wrong.filter((text) => trace.extract(new Headers({ traceparent: text })) !== undefined).length}`);
  const later = trace.extract(new Headers({ traceparent: `${good.replace("00-", "01-")}-more` }));
  lines.push(`later version ${later?.spanId}`);
}

export async function run(): Promise<string> {
  await nested();
  await late();
  await failures();
  headers();
  return lines.join("\n");
}
