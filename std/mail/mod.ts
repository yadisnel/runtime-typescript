// `rt:mail` (050): messages and the servers that carry them.

export type { EmailStyle } from "./components.ts";
export { MailError } from "./errors.ts";
export type { Mailer } from "./mailer.ts";
export type { MailMessage } from "./message.ts";
export * as mail from "./namespace.ts";
export type { MailQueue } from "./queue.ts";
