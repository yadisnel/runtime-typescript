// @smtp
// `mail.smtp` against the server of the test, and `mail.test`.
import { Bytes } from "rt:bytes";
import { HashMap } from "rt:collections";
import { mail, MailError, type Mailer, type MailMessage } from "rt:mail";
import type { i32 } from "rt:num";

const lines: string[] = [];

const MESSAGE: MailMessage = {
  from: "Ops <ops@a.example>",
  to: ["x@b.example", "nobody@b.example"],
  cc: "y@b.example",
  bcc: "x@b.example",
  replyTo: "z@a.example",
  subject: "Héllo",
  text: "Some text",
  html: "<p>Some text</p>",
  attachments: [{ filename: "a.png", content: Bytes.from([1, 2]), contentType: "image/png", cid: "a" }],
  headers: new HashMap([["X-One", "1"]]),
};

async function show(name: string, mailer: Mailer, message: MailMessage): Promise<void> {
  try {
    const { messageId, accepted, rejected, deferred } = await mailer.send(message);
    const isId = /^<[0-9a-f]{32}@a\.example>$/.test(messageId);
    lines.push(`${name}: ${isId} [${accepted.join(" ")}] [${rejected.join(" ")}] [${deferred.join(" ")}]`);
  } catch (error) {
    failed(name, error);
  }
}

function failed(name: string, error: unknown): void {
  const shown = error instanceof MailError ? `${error.code} ${error.status} ${error.isTransient}` : "another error";
  lines.push(`${name}: ${shown}`);
}

async function verify(name: string, mailer: Mailer): Promise<void> {
  try {
    await mailer.verify();
    lines.push(`${name}: in`);
  } catch (error) {
    failed(name, error);
  }
}

export async function run(): Promise<string> {
  const port: i32 = 2525;
  const server = { host: "127.0.0.1", port, secure: "none" as const };
  const mailer = mail.smtp({ ...server, auth: { user: "me", pass: "secret" } });
  await verify("verify", mailer);
  await show("message", mailer, MESSAGE);
  await show("later", mailer, { from: "later@a.example", to: "x@b.example", subject: "" });
  await show("nobody", mailer, { ...MESSAGE, to: [], cc: [], bcc: "nobody@b.example" });
  await show("some", mailer, { ...MESSAGE, recipients: ["y@b.example", "busy@b.example"] });
  await show("no address", mailer, { ...MESSAGE, to: "x at b" });
  await show("a header", mailer, { ...MESSAGE, headers: new HashMap([["X-One", "1\r\nBcc: a@b"]]) });
  await mailer.close();
  await verify("password", mail.smtp({ ...server, auth: { user: "me", pass: "wrong" } }));
  await verify("token", mail.smtp({ ...server, auth: { user: "me", oauth2Token: async () => "t" } }));
  await verify("no TLS", mail.smtp({ host: "127.0.0.1", port }));
  await verify("refused", mail.smtp({ ...server, port: 1 }));
  const tests = mail.test();
  await show("test", tests, MESSAGE);
  await show("test without recipients", tests, { ...MESSAGE, to: [], cc: [], bcc: [] });
  lines.push(`${tests.sent.length} ${tests.sent[0]?.subject}`);
  return lines.join("\n");
}
