// The messages of `rt:mail`.
import { type Bytes, partOfAny } from "../bytes/bytes.ts";
import type { HashMap } from "../collections/structures/hashmap.ts";
import type { Call } from "../lang/calls.ts";
import { wholeOf } from "../net/native.ts";

interface MailAttachment {
  filename: string;
  content: Bytes;
  contentType?: string;
  /** The name that the HTML gives to a picture after `cid:`. */
  cid?: string;
}

/** An address is `a@b.example` or `Name <a@b.example>`. */
export interface MailMessage {
  from: string;
  to: string | string[];
  cc?: string | string[];
  bcc?: string | string[];
  /** Who gets this one, when they are not all those of `to`, `cc` and `bcc`. No header says it. */
  recipients?: string[];
  replyTo?: string;
  subject: string;
  text?: string;
  html?: string;
  attachments?: MailAttachment[];
  headers?: HashMap<string, string>;
}

function putAddresses(call: Call, given: string | string[] | undefined): void {
  const none: string[] = [];
  const all = typeof given === "string" ? [given] : given ?? none;
  call.number(wholeOf(all.length));
  for (const address of all) {
    call.text(address);
  }
}

/** Adds whether there is a text, and the text. */
function putOptional(call: Call, text: string | undefined): void {
  call.flag(text !== undefined);
  if (text !== undefined) {
    call.text(text);
  }
}

export function putMessage(call: Call, message: MailMessage): Call {
  call.text(message.from).text(message.subject);
  putAddresses(call, message.to);
  putAddresses(call, message.cc);
  putAddresses(call, message.bcc);
  call.flag(message.recipients !== undefined);
  if (message.recipients !== undefined) {
    putAddresses(call, message.recipients);
  }
  putOptional(call, message.replyTo);
  putOptional(call, message.text);
  putOptional(call, message.html);
  const attachments: MailAttachment[] = message.attachments ?? [];
  call.number(wholeOf(attachments.length));
  for (const { filename, content, contentType, cid } of attachments) {
    call.text(filename).bytes(partOfAny(content));
    putOptional(call, contentType);
    putOptional(call, cid);
  }
  const { headers } = message;
  call.number(headers === undefined ? 0 : headers.size);
  if (headers !== undefined) {
    for (const [name, value] of headers.entries()) {
      call.text(name).text(value);
    }
  }
  return call;
}
