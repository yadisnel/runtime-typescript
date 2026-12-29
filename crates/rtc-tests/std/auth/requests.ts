// What `rt:auth` does with a request (047 T005): the session and the user in the state of the context, and the 401 of who
// has not signed in.
import { auth, session } from "rt:auth";
import { Ctx, HttpError } from "rt:http";
import { through } from "rt:web/middleware";

interface User {
  readonly name: string;
}

const sessions = session<{ userId: string }>({ secret: "a secret of the test" });
const loaded: string[] = [];

const users = auth<User>({
  session: sessions,
  load: async (id) => {
    loaded.push(id);
    return id === "7" ? { name: "Ana" } : null;
  },
});

function asked(cookie?: string): Ctx {
  return Ctx.of(new Request("https://a.example/", { headers: cookie === undefined ? [] : [["cookie", cookie]] }), {});
}

/** The cookie of a session, as the browser sends it back. */
async function signedIn(userId: string): Promise<string> {
  const ctx = asked();
  await sessions.write(ctx, { userId });
  const [line = ""] = ctx.answered(new Response(null)).getSetCookie();
  return line.split(";")[0] ?? "";
}

function required(ctx: Ctx): string {
  try {
    return users.require(ctx).name;
  } catch (error) {
    return error instanceof HttpError ? `${error.status} ${error.message}` : "another error";
  }
}

async function shown(cookie?: string): Promise<string> {
  const ctx = asked(cookie);
  const answer = await through(ctx, sessions.middleware(), (inner) =>
    through(inner, users, async ({ state }) =>
      new Response(`${state.session?.userId ?? "nobody"} ${state.user?.name ?? "nobody"}, ${required(ctx)}`)));
  return await answer.text();
}

export async function run(): Promise<string> {
  const lines = [await shown(), await shown(await signedIn("7")), await shown(await signedIn("8")), await shown("__Host-session=x")];
  // Without the middleware nobody knows who asks.
  lines.push(required(asked(await signedIn("7"))), loaded.join(" "));
  return lines.join("\n");
}
