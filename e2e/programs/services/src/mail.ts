// `rt:mail` against a server of mail, without TLS, with STARTTLS and with TLS from the start (050 FR-002, FR-003, FR-005).
import { Bytes } from "rt:bytes";
import { env } from "rt:config";
import { log } from "rt:log";
import { mail, MailError, type Mailer, type MailMessage } from "rt:mail";
import type { i32 } from "rt:num";

const PORT: i32 = 1025;
const MANY = 1000;
/** How long the many messages may take. */
const MOST_MS = 5000;
const BYTES = 256;

const MESSAGE: MailMessage = {
  from: "Ops Ñ <ops@a.example>",
  to: ["Ana <ana@b.example>", "nobody@c.example"],
  cc: "eva@b.example",
  bcc: "hidden@b.example",
  replyTo: "help@a.example",
  subject: "Año nuevo, a subject that is long enough for more than one line of the headers: ☀☀☀",
  text: "Hello, Ñ.\\n.\\n..two dots\\n",
  html: "<p>Hello, <b>Ñ</b><img src=\"cid:logo\"></p>",
  attachments: [
    {
      filename: "datos ñ.bin",
      content: Bytes.from(Uint8Array.from({ length: BYTES }, (_, at) => at)),
    },
    { filename: "logo.png", content: Bytes.from([1, 2, 3]), contentType: "image/png", cid: "logo" },
  ],
};

async function outcome(run: () => Promise<string>): Promise<string> {
  try {
    return await run();
  } catch (error) {
    return error instanceof MailError
      ? `${error.code} ${error.status} ${error.isTransient}`
      : String(error);
  }
}

async function verified(mailer: Mailer): Promise<string> {
  const line = await outcome(async () => {
    await mailer.verify();
    return "in";
  });
  await mailer.close();
  return line;
}

async function sent(mailer: Mailer, message: MailMessage): Promise<string> {
  return await outcome(async () => {
    const { accepted, rejected } = await mailer.send(message);
    return `[${accepted.join(" ")}] [${rejected.join(" ")}]`;
  });
}

/** With STARTTLS, or with TLS from the start: who gets in, and a message with its signature. */
export async function secured(host: string, secure: "starttls" | "tls"): Promise<string[]> {
  const server = { host, port: PORT, secure, tls: { ca: env.require("MAIL_CA") } };
  const auth = { user: "me", pass: "secret" };
  const mailer = mail.smtp({
    ...server,
    auth,
    dkim: { domain: "a.example", selector: "s1", privateKeyPem: env.require("DKIM_KEY") },
  });
  const lines = [await sent(mailer, MESSAGE)];
  await mailer.close();
  lines.push(
    await verified(mail.smtp({ ...server, auth })),
    await verified(mail.smtp({ ...server, auth: { user: "me", pass: "wrong" } })),
    await verified(mail.smtp({ host, port: PORT, secure, auth })),
  );
  return lines;
}

/** Without TLS, which the program has to ask for. */
export async function plain(host: string): Promise<string[]> {
  return [
    await verified(mail.smtp({ host, port: PORT })),
    await verified(mail.smtp({ host, port: PORT, secure: "none" })),
  ];
}

/** Many messages at once through the four connections of a mailer, and whether they took less than what 050 SC-003 says. */
export async function many(host: string): Promise<string[]> {
  const mailer = mail.smtp({ host, port: PORT, secure: "none" });
  const message = { from: "ops@a.example", to: "ana@b.example", text: "Hello." };
  const begin = performance.now();
  const lines = await Promise.all(
    Array.from({ length: MANY }, (_, at) => sent(mailer, { ...message, subject: `number ${at}` })),
  );
  const taken = performance.now() - begin;
  await mailer.close();
  log.info("messages sent", { count: MANY, ms: taken });
  return [
    `${lines.filter((line) => line === "[ana@b.example] []").length} sent`,
    taken < MOST_MS ? "in time" : `in ${taken} ms`,
  ];
}

const waiting = new Map<string, ReturnType<typeof mail.queue>>();

/** A message that a queue sends after the answer. */
export async function queued(host: string): Promise<string[]> {
  const queue = waiting.get(host) ?? mail.queue(mail.smtp({ host, port: PORT, secure: "none" }));
  waiting.set(host, queue);
  await queue.enqueue({
    from: "ops@a.example",
    to: "ana@b.example",
    subject: "from the queue",
    text: "Hello.",
  });
  return ["left"];
}
