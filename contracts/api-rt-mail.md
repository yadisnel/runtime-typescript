# Contract: `rt:mail`

Exports of `rt:mail`.

### `mail.smtp`

```ts
function smtp(options: { host: string; port?: i32; secure?: "tls" | "starttls" | "none"; auth?: { user: string; pass: string } | { user: string; oauth2Token: () => Promise<string> }; pool?: i32; timeout?: Duration; dkim?: { domain: string; selector: string; privateKeyPem: string }; tls?: { ca?: string | Bytes } }): Mailer;
```

SMTP client with STARTTLS required by default, AUTH PLAIN, LOGIN and XOAUTH2, pipelining (RFC 2920), a per-core connection pool and DKIM signing (RFC 6376, `rsa-sha256` and `ed25519-sha256`).

With `"starttls"` a server without TLS, or one that sends bytes before it, ends the connection before the
password goes. The signature covers one more `From`, `Subject` and `Date` than the message has, so nobody adds another
one on the way.

The port is 465 with `"tls"`, 587 with `"starttls"` and 25 with `"none"`; `pool` is 4 and `timeout`, for each message with
its connection, 30 seconds. A connection waits 30 seconds for another message.

### `MailError`

```ts
class MailError extends Error { code: string; status: i32; isTransient: boolean }
```

`status` is the answer of the server, as 550, or 0 for an error that is not one of its answers. `isTransient` is for those
from 400 to 499, after which the same message may go. An error of the network has its code, as `ECONNREFUSED`.

### `Mailer.prototype.send`

```ts
send(message: MailMessage): Promise<{ messageId: string; accepted: string[]; rejected: string[]; deferred: string[] }>;
```

Builds a MIME message: `multipart/alternative` with text and HTML, attachments and inline images (`cid:`), UTF-8 headers encoded per RFC 2047, `Message-ID` and `Date`.

The whole message is ASCII. A text goes as it is when its lines are short, and in quoted-printable or base64 when they are
not: the shorter of the two. A picture with a `cid` goes with the HTML in `multipart/related`, and as one more file when
there is no HTML. The addresses of `bcc` are in no header. With `recipients` the message goes to those addresses alone, and its headers
say the same. A header with a line break, or with the name of one that the
module writes, is an error that names it.

`rejected` has the addresses that the server refused, and `deferred` those of them that it may take later, because it
answered from 400 to 499. When it refuses all of them nobody gets the message, and that is a `MailError` with one of its
answers: one from 400 to 499 if there is any.

### `Mailer.prototype.verify`

```ts
verify(): Promise<void>;
```

Connects and authenticates.

### `Mailer.prototype.close`

```ts
close(): Promise<void>;
```

Closes the connections that carry no message.

### `mail.render`

```ts
function render<P>(template: Component<P>, props: P): Promise<{ html: string; text: string }>;
```

Renders a message written in JSX with the server renderer of `rt:ui`, and waits for the components that are `async`.

The rules of its `style` elements go to the `style` of each element, by their specificity and their order, and after
them what the element had. One with `!important` wins. The selectors are those of names, classes, ids and attributes, with
the combinators of CSS. What no `style` attribute can say, as `@media`, `a:hover` and a rule with others inside, stays in one `style` element.
One with a `media` other than `all` stays as it is. A `link` to a
style sheet stays as it is, and most clients do not read it.

The text comes from the HTML: a line for each block, an empty line around a paragraph and a title, `- ` or a number before
the items of a list, the `alt` of a picture, and the address of a link in brackets unless its text is that address. What
`display: none` or `hidden` hide is not in it.

### `EmailStyle`

```ts
interface EmailStyle { color?: string; background?: string; padding?: string; align?: "left" | "center" | "right" }
```

How a component of a message looks, with values of CSS. One that could end its declaration, or that has a `url()`, is left out.

### `mail.Email`

```ts
function Email(props: { lang?: string; children: JSX.Element }): JSX.Element;
```

The document of a message: a column of 600 pixels in the middle, or as wide as the screen in a smaller one. This component
and the ones below write tables and `style` attributes, which every client shows. The text that they are given is escaped, and a
`javascript:` address becomes `about:blank`.

### `mail.Section`

```ts
function Section(props: { children: JSX.Element } & EmailStyle): JSX.Element;
```

A part as wide as the message.

### `mail.Row`

```ts
function Row(props: { children: JSX.Element } & EmailStyle): JSX.Element;
```

Columns side by side. Its children are `mail.Column`.

### `mail.Column`

```ts
function Column(props: { children: JSX.Element; width?: string } & EmailStyle): JSX.Element;
```

`width` is a length of CSS, as `"50%"`. Without it the columns share the room.

### `mail.Text`

```ts
function Text(props: { children: JSX.Element } & EmailStyle): JSX.Element;
```

A paragraph.

### `mail.Heading`

```ts
function Heading(props: { children: JSX.Element; level?: 1 | 2 | 3 } & EmailStyle): JSX.Element;
```

A title, of level 1 by default.

### `mail.Button`

```ts
function Button(props: { href: string; children: string } & EmailStyle): JSX.Element;
```

A link in a cell with a background, which Outlook shows too.

### `mail.Link`

```ts
function Link(props: { href: string; children: JSX.Element } & EmailStyle): JSX.Element;
```

A link inside a text.

### `mail.Img`

```ts
function Img(props: { src: string; alt: string; width?: i32; height?: i32 }): JSX.Element;
```

A picture, from an address of the web or from a file of the message with `cid:` and its `cid`. The sizes are in pixels.

### `mail.Hr`

```ts
function Hr(props: { color?: string }): JSX.Element;
```

A line between two parts.

### `mail.Preview`

```ts
function Preview(props: { children: string }): JSX.Element;
```

What the list of messages shows after the subject. The message does not show it, and its text does not have it.

### `mail.queue`

```ts
function queue(mailer: Mailer, options?: { retries?: i32; backend?: "core" | RedisBackend | NatsBackend; name?: string }): MailQueue;
```

Sends through a server `task` with retries and backoff; a 4xx SMTP answer is retried, a 5xx is not. `retries` is 3
by default, the first wait 1 second and each one after it twice as long. An error of the network is retried too, and one
of the options of the mailer is not. When the server takes some recipients and defers others, the message goes again
only to the deferred ones. The message that does not go is an error in the log, and so is the number of the recipients
that the server refuses.

With a client of `rt:redis` or `rt:nats` as the `backend`, the messages wait in that server, and the end of the process
loses none. `name` is what the queue is called there, `mail` by default; two queues of a program have two names.
Each message is sent at least once: one whose process ends before it says that it was sent goes out again.

### `MailQueue.prototype.enqueue`

```ts
enqueue(message: MailMessage): Promise<void>;
```

Leaves a copy of the message, and is settled before it goes. A message that no server would take, without recipients or
with a wrong address, throws the `MailError` of `Mailer.prototype.send` here.

### `mail.test`

```ts
function test(): Mailer & { readonly sent: MailMessage[] };
```

An in-memory mailer for tests.

### `MailMessage`

```ts
interface MailMessage { from: string; to: string | string[]; cc?: string | string[]; bcc?: string | string[]; recipients?: string[]; replyTo?: string; subject: string; text?: string; html?: string; attachments?: { filename: string; content: Bytes; contentType?: string; cid?: string }[]; headers?: HashMap<string, string> }
```

An address is `a@b.example` or `Name <a@b.example>`, validated with the `Email` format. A domain with other
letters than those of ASCII goes in its `xn--` form.
