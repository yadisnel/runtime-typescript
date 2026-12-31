// `mail.queue` with mailers that fail.
import { Bytes } from "rt:bytes";
import { HashMap } from "rt:collections";
import { mail, MailError, type Mailer, type MailMessage } from "rt:mail";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];
const MESSAGE: MailMessage = {
  from: "ops@a.example",
  to: ["x@b.example"],
  subject: "one",
  attachments: [{ filename: "a.bin", content: Bytes.from([1, 2]) }],
  headers: new HashMap([["X-One", "1"]]),
};

/** A mailer whose first attempts fail with the errors of `errors`. */
function failing(name: string, errors: Error[]): Mailer {
  return {
    send: async (message) => {
      const error = errors.shift();
      lines.push(`${name}: ${message.subject} ${error?.message ?? "goes"}`);
      if (error !== undefined) {
        throw error;
      }
      return { messageId: "<1@a.example>", accepted: [], rejected: ["x@b.example"], deferred: [] };
    },
    verify: async () => {},
    close: async () => {},
  };
}

/** A mailer whose server takes `busy@b.example` after `waits` attempts, and never `nobody@b.example`. */
function busy(name: string, waits: i32): Mailer {
  let left = waits;
  return {
    send: async ({ to, recipients }) => {
      const wanted = recipients ?? [to].flat();
      lines.push(`${name}: ${wanted.join(" ")} of ${[to].flat().length}`);
      const deferred = left > 0 ? wanted.filter((one) => one.startsWith("busy")) : [];
      left -= 1;
      const rejected = [...deferred, ...wanted.filter((one) => one.startsWith("nobody"))];
      const accepted = wanted.filter((one) => !rejected.includes(one));
      return { messageId: `<${name}@a.example>`, accepted, rejected, deferred };
    },
    verify: async () => {},
    close: async () => {},
  };
}

function refused(status: i32): MailError {
  return new MailError(`${status}`, "ERR_SMTP_REFUSED", status);
}

export async function run(): Promise<string> {
  const tests = mail.test();
  const queue = mail.queue(tests);
  const message = { ...MESSAGE };
  await queue.enqueue(message);
  message.subject = "changed";
  lines.push(`before: ${tests.sent.length}`);
  await mail.queue(failing("later", [refused(451)]), { retries: 1 }).enqueue(MESSAGE);
  await mail.queue(failing("network", [new Error("reset")]), { retries: 1 }).enqueue(MESSAGE);
  await mail.queue(failing("never", [refused(550)])).enqueue(MESSAGE);
  await mail.queue(failing("no retries", [refused(451)]), { retries: 0 }).enqueue(MESSAGE);
  const several = { ...MESSAGE, to: ["x@b.example", "busy@b.example", "nobody@b.example"] };
  await mail.queue(busy("waits", 1)).enqueue(several);
  await mail.queue(busy("gives up", 9), { retries: 1 }).enqueue(several);
  try {
    await queue.enqueue({ ...MESSAGE, to: "x at b" });
  } catch (error) {
    lines.push(`wrong: ${error instanceof MailError ? error.code : "another error"}`);
  }
  await sleep(Duration.millis(1500));
  const [sent] = tests.sent;
  lines.push(
    `sent: ${sent?.subject} ${sent?.attachments?.[0]?.content.length} ${sent?.headers?.get("X-One")}`,
  );
  return lines.join("\n");
}
