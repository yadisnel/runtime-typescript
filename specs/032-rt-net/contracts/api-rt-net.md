# Contract: `rt:net`

Exports of `rt:net` as namespace objects `tcp`, `udp`, `tls`, `dns`, `unix`, `ip` and the classes they return.

### `tcp.connect`

```ts
function connect(host: string, port: i32, options?: { timeout?: Duration; noDelay?: boolean; keepAlive?: Duration; signal?: AbortSignal; localAddress?: string }): Promise<TcpStream>;
```

Resolves through the own DNS resolver (D-007), tries addresses with Happy Eyeballs (RFC 8305).

### `tcp.listen`

```ts
function listen(address: string, port: i32, options?: { backlog?: i32; steer?: "cpu" | "hash" }): TcpListener;
```

One socket per core with `SO_REUSEPORT` (002); `accept` runs on each core.

### `TcpListener`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpListener.prototype.accept`

```ts
accept(): Promise<TcpStream>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpListener.prototype.localAddr`

```ts
readonly localAddr: SocketAddr;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpListener.prototype.close`

```ts
close(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpListener.prototype.[Symbol.asyncIterator]`

```ts
[Symbol.asyncIterator](): AsyncIterator<TcpStream>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.read`

```ts
read(buf?: Uint8Array): Promise<Bytes | null>;
```

`null` at end of stream; without a buffer returns the engine's buffer as `Bytes` without copying.

### `TcpStream.prototype.write`

```ts
write(data: Bytes | Uint8Array | string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.readable`

```ts
readonly readable: ReadableStream<Uint8Array>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.writable`

```ts
readonly writable: WritableStream<Uint8Array>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.setNoDelay`

```ts
setNoDelay(on: boolean): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.setKeepAlive`

```ts
setKeepAlive(idle: Duration | null): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.localAddr`

```ts
readonly localAddr: SocketAddr;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.remoteAddr`

```ts
readonly remoteAddr: SocketAddr;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.shutdown`

```ts
shutdown(how: "read" | "write" | "both"): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TcpStream.prototype.close`

```ts
close(): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `udp.bind`

```ts
function bind(address: string, port: i32, options?: { reusePort?: boolean; broadcast?: boolean }): UdpSocket;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.send`

```ts
send(data: Bytes | Uint8Array, host: string, port: i32): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.recv`

```ts
recv(): Promise<{ data: Bytes; from: SocketAddr }>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.connect`

```ts
connect(host: string, port: i32): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.joinMulticast`

```ts
joinMulticast(group: string, iface?: string): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.leaveMulticast`

```ts
leaveMulticast(group: string, iface?: string): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.setBroadcast`

```ts
setBroadcast(on: boolean): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.setTtl`

```ts
setTtl(ttl: i32): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.localAddr`

```ts
readonly localAddr: SocketAddr;
```

Behaviour as described; errors carry the stable codes of this specification.

### `UdpSocket.prototype.close`

```ts
close(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `tls.connect`

```ts
function connect(host: string, port: i32, options?: TlsClientOptions): Promise<TlsStream>;
```

`rt-tls` client with the roots of `rt-roots` (D-049); options `ca`, `cert`, `key`, `alpn`, `servername`, `minVersion`, `insecureSkipVerify` (refused in release builds unless `RT_ALLOW_INSECURE_TLS=1`), `ocsp` and `crl`.

`ocsp` says what to do with the OCSP response of the server (FR-013). The client never asks the CA itself.

| `ocsp` | Asks for the response | No response, or one that says unknown | Response that says revoked or does not check |
| --- | --- | --- | --- |
| `"stapled"` (default) | yes | goes on; `ERR_TLS_CERT` if the certificate is must-staple | `ERR_TLS_CERT` |
| `"required"` | yes | `ERR_TLS_CERT` | `ERR_TLS_CERT` |
| `"off"` | no | goes on | not asked for |

`crl` is a PEM text with CRLs. When it is given, every certificate of the path below the root needs a current CRL of its
issuer: `ERR_TLS_CERT` when it is revoked or no CRL covers it.

### `tls.upgrade`

```ts
function upgrade(stream: TcpStream, options?: TlsClientOptions): Promise<TlsStream>;
```

STARTTLS.

### `tls.serverConfig`

```ts
function serverConfig(options: { cert: string | Bytes; key: string | Bytes; alpn?: string[]; clientCa?: string | Bytes; requireClientCert?: boolean; clientCrl?: string | Bytes; ocspResponse?: Bytes; minVersion?: "1.2" | "1.3" }): TlsServerConfig;
```

PEM inputs; one TLS configuration per core; certificate reload without restart through `TlsServerConfig.reload`. `ocspResponse` is the DER response stapled
for the clients that ask. A client certificate is checked against `clientCrl` as `crl` in `tls.connect`; without it, its
revocation is not checked.

### `TlsServerConfig.prototype.reload`

```ts
reload(options: { cert: string | Bytes; key: string | Bytes }): void;
```

Applied on every core for new handshakes.

### `TlsStream.prototype.alpnProtocol`

```ts
readonly alpnProtocol: string | null;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TlsStream.prototype.peerCertificate`

```ts
readonly peerCertificate: Certificate | null;
```

Subject, issuer, validity, SANs and DER bytes.

### `TlsStream.prototype.protocolVersion`

```ts
readonly protocolVersion: "TLSv1.2" | "TLSv1.3";
```

Behaviour as described; errors carry the stable codes of this specification.

### `dns.lookup`

```ts
function lookup(host: string, options?: { family?: 4 | 6 | 0; all?: boolean }): Promise<string[]>;
```

The addresses of `host`, IPv4 first. An address gives itself. `localhost` and the names under it are of the machine and
reach no server. The others are looked for in `/etc/hosts` and then in the DNS, where a short name is tried with the
`search` list of `/etc/resolv.conf`, whose changes count within five seconds. Each core keeps the answers for their TTL,
one day at most, and the absence of a name for the time that its zone says, one hour at most.

A name outside ASCII is given in its `xn--` form. A name that is not there gives `ERR_DNS_NOTFOUND`. When every server
fails or does not answer in time the error is `ERR_DNS_NO_SERVER`, also for the functions below.

### `dns.resolve4`

```ts
function resolve4(host: string): Promise<{ address: string; ttl: i32 }[]>;
```

The `A` records in the DNS. `host` is a complete name: neither `/etc/hosts` nor the `search` list counts, here and in the
other functions that ask for one type. `ttl` is the time that is left.

### `dns.resolve6`

```ts
function resolve6(host: string): Promise<{ address: string; ttl: i32 }[]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `dns.resolveCname`

```ts
function resolveCname(host: string): Promise<string[]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `dns.resolveMx`

```ts
function resolveMx(host: string): Promise<{ exchange: string; priority: i32 }[]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `dns.resolveTxt`

```ts
function resolveTxt(host: string): Promise<string[][]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `dns.resolveSrv`

```ts
function resolveSrv(name: string): Promise<{ name: string; port: i32; priority: i32; weight: i32 }[]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `dns.reverse`

```ts
function reverse(ip: string): Promise<string[]>;
```

PTR records.

### `unix.connect`

```ts
function connect(path: string): Promise<TcpStream>;
```

Unix domain stream sockets share the `TcpStream` API.

### `unix.listen`

```ts
function listen(path: string): TcpListener;
```

One listener on core 0, connections spread to cores by round robin.

### `ip.isIP`

```ts
function isIP(s: string): 0 | 4 | 6;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ip.parse`

```ts
function parse(s: string): IpAddr;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ip.inCidr`

```ts
function inCidr(addr: string, cidr: string): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ip.isPrivate`

```ts
function isPrivate(addr: string): boolean;
```

RFC 1918, RFC 4193, loopback and link-local.

### `SocketAddr`

```ts
interface SocketAddr { address: string; port: i32; family: 4 | 6 | "unix" }
```

Behaviour as described; errors carry the stable codes of this specification.

### `NetError`

```ts
class NetError extends Error { code: string; syscall: string }
```

`ECONNREFUSED`, `ETIMEDOUT`, `EHOSTUNREACH`, `ERR_DNS_NOTFOUND`, `ERR_TLS_HANDSHAKE`, `ERR_TLS_CERT`, `ERR_TLS_KEY_LIMIT` (FR-014) and the rest.
