// The actions of forms: the result with the errors of the fields and their values, without
// the passwords, for the client runtime and for a browser without JavaScript, which gets it in a cookie that one page reads.
// @filename: a.server.ts
import { type Ctx, FnError, formAction, query, redirect } from "rt:http";

interface SignUp {
  email: string;
  age: i32;
  password: string;
  code?: string;
}

export const users = query(() => 1);

export const signUp = formAction(async (_: Ctx, { email, age, password }: SignUp) => {
  switch (email) {
    case "taken":
      throw new FnError(409, "ERR_TAKEN", "Somebody has this email");
    case "home":
      redirect("/home");
      break;
    case "broken":
      throw new TypeError("a secret");
  }
  return `${email} ${age} ${password.length}`;
}, { invalidates: [users], secrets: ["code"] });

/** The files are no part of the input. */
export const photo = formAction(async (ctx: Ctx, { title }: { title: string }) => {
  const file = (await ctx.req.formData()).get("photo");
  return file instanceof File ? `${title} ${file.name} ${file.size}` : "no photo";
});

// @filename: main.ts
import { type ActionResult, Ctx, csrfToken } from "rt:http";
import { withFunctions } from "rt:http/functions";
import { photo, signUp, users } from "./a.server.ts";

const HOST = "https://a.example";
const app = withFunctions([{ name: "sign", label: "a.server.ts#sign", of: signUp }, { name: "photo", label: "a.server.ts#photo", of: photo }, { name: "users", label: "a.server.ts#users", of: users }], {
  fetch: (_, ctx) => new Response(csrfToken(ctx)),
});

// The compiler writes the code of the inputs and the outputs for an application.
export default app;

const FORM = "application/x-www-form-urlencoded";
const TOKEN = "t".repeat(43);

async function sent(body: string, headers: [string, string][], name = "sign"): Promise<Response> {
  const all: [string, string][] = [["cookie", `__Host-rt-csrf=${TOKEN}`], ["origin", HOST], ...headers];
  const ctx = Ctx.of(new Request(`${HOST}/_rt/fn/${name}`, { method: "POST", headers: all, body }), {});
  try {
    const answer = await app.fetch(ctx.req, ctx);
    const text = await answer.text();
    return new Response(text === "" ? null : text, { status: answer.status, headers: ctx.answered(answer) });
  } catch (error) {
    return new Response(`thrown ${error instanceof Error ? error.message : ""}`, { status: 500 });
  }
}

/** A form with a field and a file. */
const UPLOAD = [
  "--x",
  'content-disposition: form-data; name="title"',
  "",
  "sea",
  "--x",
  'content-disposition: form-data; name="photo"; filename="a.bin"',
  "",
  "12345",
  "--x--",
  "",
].join("\r\n");

async function called(body: string, kind = FORM, name = "sign"): Promise<string> {
  const answer = await sent(body, [["content-type", kind], ["x-rt-csrf", TOKEN]], name);
  const told = answer.headers.get("x-rt-invalidate") ?? answer.headers.get("x-rt-redirect");
  return `${answer.status} ${told} ${await answer.text()}`;
}

function shown(result: ActionResult<string> | undefined): string {
  if (result === undefined) {
    return "nothing";
  }
  if (result.ok) {
    return `value ${result.value}`;
  }
  const errors = [...result.fieldErrors].map(([name, texts]) => `${name}: ${texts.join(", ")}`);
  const values = [...result.values].map(([name, value]) => `${name}=${value.slice(0, 20)}`);
  return `errors [${errors.join("; ")}] form ${result.formError} values [${values.join("; ")}]`;
}

/** Sends the form as a browser without JavaScript, and then asks for its page twice. */
async function posted(body: string): Promise<string> {
  const kind: [string, string][] = [["content-type", FORM], ["accept", "text/html"], ["referer", `${HOST}/join?a=1`]];
  const answer = await sent(`${body}&rt-csrf=${TOKEN}`, kind);
  const [line = ""] = answer.headers.getSetCookie();
  const [cookie = "", ...attributes] = line.split("; ");
  const page = (given: string): Ctx =>
    Ctx.of(new Request(`${HOST}/join?a=1`, { headers: [["cookie", given]] }), {});
  const first = page(cookie);
  const result = shown(signUp.resultOf(first));
  return [
    `${answer.status} ${answer.headers.get("location")} ${attributes.join(" ")} ${cookie.length <= 4096}`,
    `  ${cookie.includes("ana") ? "the cookie shows its values" : result}`,
    // The answer of the page deletes the cookie.
    `  then ${shown(signUp.resultOf(first))}, with another key ${shown(signUp.resultOf(page(`${cookie.slice(0, -4)}AAAA`)))}`,
  ].join("\n");
}

export async function run(): Promise<string> {
  const right = "email=ana&age=30&password=1234";
  const direct = Ctx.of(new Request(HOST), {});
  const form = new FormData();
  form.append("email", "eva");
  const forged = await sent(right, [["content-type", FORM]]);
  const out = [
    await called(right),
    await called("email=ana&age=old&password=1234&code=77&pin=5&rt-secret=pin"),
    await called("email=taken&age=30&password=1234"),
    await called("email=home&age=30&password=1234"),
    await called("email=broken&age=30&password=1234"),
    await called(JSON.stringify({ email: "ana", age: 30, password: "1" }), "application/json"),
    await called(JSON.stringify({ email: "ana", age: "30" }), "application/json"),
    await called(UPLOAD, "multipart/form-data; boundary=x", "photo"),
    await posted(right),
    await posted("email=ana&age=old&password=1234"),
    await posted("email=taken&age=30&password=1234"),
    await posted(`email=ana&age=old&password=1234&note=${"n".repeat(5000)}`),
    await posted(`email=${"a".repeat(5000)}&age=30&password=1234`),
    `without a token ${forged.status}`,
    shown(await signUp.call(direct, { email: "ana", age: 1, password: "" })),
    shown(await signUp.call(direct, form)),
  ];
  return out.join("\n");
}
