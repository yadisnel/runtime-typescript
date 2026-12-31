// `session` with a request: what the browser is told of its cookie, the copies of one, the secret of the program and the
// secrets that are none.
// @std: cli/process
import { session, type SessionManager, type SessionOptions } from "rt:auth";
import { Bytes } from "rt:bytes";
import { replaceEnvironment } from "rt:cli/process";
import { CryptoError } from "rt:crypto";
import { Ctx } from "rt:http";
import { Duration } from "rt:time";

interface User {
  userId: string;
}

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function asked(cookie?: string): Ctx {
  return Ctx.of(
    new Request("https://a.example/", {
      headers: cookie === undefined ? [] : [["cookie", cookie]],
    }),
    {},
  );
}

/** The `Set-Cookie` of an answer. */
function told(ctx: Ctx): string {
  return ctx.answered(new Response(null)).getSetCookie().join(" | ");
}

/** The cookie as the browser sends it back. */
function sentBack(line: string): string {
  return line.split(";")[0] ?? "";
}

/** The line without what is of each run: the sealed text and the date, which is told apart. */
function shape(line: string): string {
  return line.replace(/=[^;]+/, "=…").replace(/Expires=[^;]+/, "Expires=…");
}

async function signedIn(sessions: SessionManager<User>): Promise<string> {
  const ctx = asked();
  await sessions.write(ctx, { userId: "7" });
  return told(ctx);
}

async function attributes(): Promise<void> {
  const sessions = session<User>({ secret: "a secret", ttl: Duration.hours(2) });
  const line = await signedIn(sessions);
  show("written", shape(line));
  const expires = Date.parse(/Expires=([^;]+)/.exec(line)?.[1] ?? "");
  show("minutes", Math.round((expires - Date.now()) / 60_000));
  show("another name", shape(await signedIn(session<User>({ secret: "a secret", cookie: "sid" }))));
  const ctx = asked(sentBack(line));
  await sessions.destroy(ctx);
  show("destroyed", told(ctx));
  show("read after it", await sessions.read(ctx));
  const nobody = asked();
  await sessions.regenerate(nobody);
  show("nobody regenerates", told(nobody) === "");
}

/** Without a store the server cannot end a session that somebody has copied. */
async function copies(): Promise<void> {
  const sessions = session<User>({ secret: "a secret" });
  const copy = sentBack(await signedIn(sessions));
  await sessions.regenerate(asked(copy));
  await sessions.destroy(asked(copy));
  show("a copy", (await sessions.read(asked(copy)))?.userId);
}

/** Without `rolling`, a session that is read keeps its end. */
async function still(): Promise<void> {
  const sessions = session<User>({ secret: "a secret", ttl: Duration.millis(300) });
  const cookie = sentBack(await signedIn(sessions));
  const until = Date.now() + 200;
  while (Date.now() < until) {
    // The time of the clock goes by.
  }
  const ctx = asked(cookie);
  show("in its second half", (await sessions.read(ctx))?.userId);
  show("not written again", told(ctx) === "");
}

/** Each manager reads the variable when it needs it, as each replica does. */
async function ofReplicas(): Promise<void> {
  replaceEnvironment(new Map([["RT_SECRET", "of the replicas"]]));
  const cookie = sentBack(await signedIn(session<User>()));
  show("another replica", (await session<User>().read(asked(cookie)))?.userId);
  show(
    "the same secret",
    (await session<User>({ secret: "of the replicas" }).read(asked(cookie)))?.userId,
  );
  replaceEnvironment(new Map([["RT_SECRET", "another"]]));
  show("another secret", await session<User>().read(asked(cookie)));
  replaceEnvironment(new Map<string, string>());
  show("no variable", await session<User>().read(asked(cookie)));
}

function refused(options: SessionOptions): string {
  try {
    session<User>(options);
    return "taken";
  } catch (error) {
    return error instanceof CryptoError ? error.code : "another error";
  }
}

export async function run(): Promise<string> {
  await attributes();
  await copies();
  await still();
  await ofReplicas();
  show("no secrets", refused({ secret: [] }));
  show("an empty one", refused({ secret: "" }));
  show("an empty one of two", refused({ secret: ["a secret", Bytes.empty()] }));
  return lines.join("\n");
}
