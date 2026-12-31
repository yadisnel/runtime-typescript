// The exports of `rt:mail` as its contracts declare them, for the programs of the suites until `std/mail` exists.

import type { HashMap } from "rt:collections";
import type { Bytes } from "rt:bytes";
import type { NatsBackend, RedisBackend } from "rt:http";
import type { Duration } from "rt:time";
import type { Component, JSX } from "rt:ui";

export interface MailMessage { from: string; to: string | string[]; cc?: string | string[]; bcc?: string | string[]; recipients?: string[]; replyTo?: string; subject: string; text?: string; html?: string; attachments?: { filename: string; content: Bytes; contentType?: string; cid?: string }[]; headers?: HashMap<string, string> }

export declare class Mailer {
  send(message: MailMessage): Promise<{ messageId: string; accepted: string[]; rejected: string[]; deferred: string[] }>;
  verify(): Promise<void>;
  close(): Promise<void>;
}

export declare class MailError extends Error { code: string; status: i32; isTransient: boolean }

export declare class MailQueue {
  enqueue(message: MailMessage): Promise<void>;
}

export declare const mail: {
  smtp(options: { host: string; port?: i32; secure?: "tls" | "starttls" | "none"; auth?: { user: string; pass: string } | { user: string; oauth2Token: () => Promise<string> }; pool?: i32; timeout?: Duration; dkim?: { domain: string; selector: string; privateKeyPem: string }; tls?: { ca?: string | Bytes } }): Mailer;
  render<P>(template: Component<P>, props: P): Promise<{ html: string; text: string }>;
  Email(props: { lang?: string; children: JSX.Element }): JSX.Element;
  Section(props: { children: JSX.Element } & EmailStyle): JSX.Element;
  Row(props: { children: JSX.Element } & EmailStyle): JSX.Element;
  Column(props: { children: JSX.Element; width?: string } & EmailStyle): JSX.Element;
  Text(props: { children: JSX.Element } & EmailStyle): JSX.Element;
  Heading(props: { children: JSX.Element; level?: 1 | 2 | 3 } & EmailStyle): JSX.Element;
  Button(props: { href: string; children: string } & EmailStyle): JSX.Element;
  Link(props: { href: string; children: JSX.Element } & EmailStyle): JSX.Element;
  Img(props: { src: string; alt: string; width?: i32; height?: i32 }): JSX.Element;
  Hr(props: { color?: string }): JSX.Element;
  Preview(props: { children: string }): JSX.Element;
  queue(mailer: Mailer, options?: { retries?: i32; backend?: "core" | RedisBackend | NatsBackend; name?: string }): MailQueue;
  test(): Mailer & { readonly sent: MailMessage[] };
};

export interface EmailStyle { color?: string; background?: string; padding?: string; align?: "left" | "center" | "right" }
