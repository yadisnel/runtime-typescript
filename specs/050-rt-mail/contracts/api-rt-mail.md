# Contract: `rt:mail`

Exports of `rt:mail`.

### `mail.smtp`

```ts
function smtp(options: { host: string; port?: i32; secure?: "tls" | "starttls" | "none"; auth?: { user: string; pass: string } | { user: string; oauth2Token: () => Promise<string> }; pool?: i32; timeout?: Duration; dkim?: { domain: string; selector: string; privateKeyPem: string } }): Mailer;
```

SMTP client (D-027) with STARTTLS required by default, AUTH PLAIN, LOGIN and XOAUTH2, pipelining (RFC 2920), a per-core connection pool and DKIM signing (RFC 6376, `rsa-sha256` and `ed25519-sha256`).

With `"starttls"` a server without TLS, or one that sends bytes before it, ends the connection before the
password goes. The signature covers one more `From`, `Subject` and `Date` than the message has, so nobody adds another
one on the way.

### `Mailer.prototype.send`

```ts
send(message: MailMessage): Promise<{ messageId: string; accepted: string[]; rejected: string[] }>;
```

Builds a MIME message: `multipart/alternative` with text and HTML, attachments and inline images (`cid:`), UTF-8 headers encoded per RFC 2047, `Message-ID` and `Date`.

The whole message is ASCII. A text goes as it is when its lines are short, and in quoted-printable or base64 when they are
not: the shorter of the two. A picture with a `cid` goes with the HTML in `multipart/related`, and as one more file when
there is no HTML. The addresses of `bcc` are in no header. A header with a line break, or with the name of one that the
module writes, is an error that names it.

### `Mailer.prototype.verify`

```ts
verify(): Promise<void>;
```

Connects and authenticates.

### `Mailer.prototype.close`

```ts
close(): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `mail.render`

```ts
function render<P>(template: Component<P>, props: P): Promise<{ html: string; text: string }>;
```

Renders a JSX email (section 12.1, "email templates with JSX") with `rt:ui` server rendering, inlines CSS into `style` attributes, and derives the text version from the HTML.

### `mail.Email`

```ts
function Email(props: { lang?: string; children: JSX.Element }): JSX.Element;
```

Email layout primitives that render to table-based HTML that common clients display: `Email`, `Section`, `Row`, `Column`, `Button`, `Text`, `Heading`, `Img`, `Hr`, `Link`, `Preview`.

### `mail.Section`

```ts
function Section(props: { children: JSX.Element } & EmailStyle): JSX.Element;
```

Behaviour as described; errors carry the stable codes of this specification.

### `mail.Button`

```ts
function Button(props: { href: string; children: string } & EmailStyle): JSX.Element;
```

Behaviour as described; errors carry the stable codes of this specification.

### `mail.Preview`

```ts
function Preview(props: { children: string }): JSX.Element;
```

Hidden preheader text.

### `mail.queue`

```ts
function queue(mailer: Mailer, options?: { retries?: i32; backend?: "core" | RedisBackend | NatsBackend }): MailQueue;
```

Sends through a server `task` (044) with retries and backoff; a 4xx SMTP answer is retried, a 5xx is not.

### `MailQueue.prototype.enqueue`

```ts
enqueue(message: MailMessage): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `mail.test`

```ts
function test(): Mailer & { sent: MailMessage[] };
```

An in-memory mailer for tests (055).

### `MailMessage`

```ts
interface MailMessage { from: string; to: string | string[]; cc?: string | string[]; bcc?: string | string[]; replyTo?: string; subject: string; text?: string; html?: string; attachments?: { filename: string; content: Bytes; contentType?: string; cid?: string }[]; headers?: HashMap<string, string> }
```

An address is `a@b.example` or `Name <a@b.example>`, validated with the `Email` format of 048. A domain with other
letters than those of ASCII goes in its `xn--` form.
