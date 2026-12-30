// The first mail that somebody gets.
import { env } from "rt:config";
import { task } from "rt:http";
import { mail } from "rt:mail";
import { i32 } from "rt:num";

const mailer = mail.smtp({
  host: env.get("SMTP_HOST") ?? "localhost",
  port: i32.parse(env.get("SMTP_PORT") ?? "1025"),
  secure: "none",
});

export const welcome = task(
  async ({ to, subject, text }: { to: string; subject: string; text: string }) => {
    await mailer.send({ from: "fullstack@example.com", to, subject, text });
  },
);
