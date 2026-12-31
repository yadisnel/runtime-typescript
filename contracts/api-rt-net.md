# Contract: `rt:net`

Exports of `rt:net` as namespace objects `tcp`, `udp`, `tls`, `dns`, `unix`, `ip` and the classes they return.

### `tcp.connect`

```ts
function connect(host: string, port: i32, options?: { timeout?: Duration; noDelay?: boolean; keepAlive?: Duration; signal?: AbortSignal; localAddress?: string }): Promise<TcpStream>;
```

Resolves through the own DNS resolver and tries the addresses with Happy Eyeballs (RFC 8305). `host` may be an
address, and one of IPv6 may have a zone. `timeout` covers the name and the connection, and gives `ETIMEDOUT`. `noDelay` is
on unless it is `false`. `keepAlive` is as in `setKeepAlive`. With `localAddress`, only the addresses of its family count.
When `signal` is aborted the attempts end and its reason is thrown. If the addresses of IPv4 are known and those of IPv6
are not, it waits 50 ms for them before it starts.

A port outside 0 to 65535 throws a `RangeError` with `ERR_SOCKET_BAD_PORT`, here and in every function that takes one.

### `tcp.listen`

```ts
function listen(address: string, port: i32, options?: { backlog?: i32; steer?: "cpu" | "hash" }): TcpListener;
```

One socket per core with `SO_REUSEPORT`; `accept` runs on each core. `address` is an IP address: `0.0.0.0` for every
one of IPv4 and `::` for every one of both families. With port 0 the system chooses one, which `localAddr` has. `backlog` is
how many connections wait for `accept`, 4096 unless it is given.

### `TcpListener`

```ts
private constructor();
```

What takes the connections to an address. The end of a `using` block closes it.

### `TcpListener.prototype.accept`

```ts
accept(): Promise<TcpStream>;
```

The next connection of this core, with `TCP_NODELAY` on. It fails with `ECONNABORTED` when `close` is called while it waits,
and with `EBADF` after it.

### `TcpListener.prototype.localAddr`

```ts
readonly localAddr: SocketAddr;
```

The address and the port that the system gave.

### `TcpListener.prototype.close`

```ts
close(): void;
```

Takes no more connections. Those that it gave go on. Closing twice does nothing.

### `TcpListener.prototype.[Symbol.asyncIterator]`

```ts
[Symbol.asyncIterator](): AsyncIterator<TcpStream>;
```

The connections, until `close`.

### `TcpStream`

```ts
private constructor();
```

A connection. The end of an `await using` block closes it.

### `TcpStream.prototype.read`

```ts
read(buf?: Uint8Array): Promise<Bytes | null>;
```

The next bytes that arrive, and `null` at the end. Without an array it gives all of them, in the memory where they were
read. With `buf` it copies into its start as many as fit and gives those; the next `read` gives the rest. Reads that wait at
the same time end in order.

### `TcpStream.prototype.write`

```ts
write(data: Bytes | Uint8Array | string): Promise<void>;
```

Ends when the system has all the bytes. Those of a text are its UTF-8. Writes go in the order of their calls.

### `TcpStream.prototype.readable`

```ts
readonly readable: ReadableStream<Uint8Array>;
```

What arrives, up to the end of the other side. It reads from the connection when somebody asks for a part, and `cancel` leaves
the connection open.

### `TcpStream.prototype.writable`

```ts
readonly writable: WritableStream<Uint8Array>;
```

What goes. `close` tells the other side that nothing more comes, as `shutdown("write")`. `abort` makes the write in
progress fail and closes the connection.

### `TcpStream.prototype.setNoDelay`

```ts
setNoDelay(on: boolean): void;
```

`TCP_NODELAY`: whether small writes go at once.

### `TcpStream.prototype.setKeepAlive`

```ts
setKeepAlive(idle: Duration | null): void;
```

After `idle` without a word from the other side, asks it once per second whether it lives, and ends the connection after ten
questions without an answer. A part of a second counts as a whole one. `null` turns it off.

### `TcpStream.prototype.localAddr`

```ts
readonly localAddr: SocketAddr;
```

The address of this side.

### `TcpStream.prototype.remoteAddr`

```ts
readonly remoteAddr: SocketAddr;
```

The address of the other side. That of an IPv4 client of a listener on `::` is the IPv4 one.

### `TcpStream.prototype.shutdown`

```ts
shutdown(how: "read" | "write" | "both"): void;
```

Ends the reads, whose next one gives `null`, or the writes, and then the other side reads its end. The writes in progress end
before.

### `TcpStream.prototype.close`

```ts
close(): Promise<void>;
```

Ends the connection after the writes in progress. Closing twice does nothing, and the other operations give `EBADF` after it.

### `udp.bind`

```ts
function bind(address: string, port: i32, options?: { reusePort?: boolean; broadcast?: boolean }): UdpSocket;
```

A socket on an IP address and a port, 0 for one that the system chooses. `reusePort` lets other sockets have the same
place, as
one per core. `broadcast` is as `setBroadcast(true)`.

### `UdpSocket`

```ts
private constructor();
```

A socket that sends and gets datagrams. The end of a `using` block closes it.

### `UdpSocket.prototype.send`

```ts
send(data: Bytes | Uint8Array, host: string, port: i32): Promise<void>;
```

Sends one datagram. `host` is an address or a name. An IPv6 socket on `::` also sends to IPv4.

### `UdpSocket.prototype.recv`

```ts
recv(): Promise<{ data: Bytes; from: SocketAddr }>;
```

The next datagram, whole, and who sent it. Those that wait at the same time end in order.

### `UdpSocket.prototype.connect`

```ts
connect(host: string, port: i32): Promise<void>;
```

From then on the socket gets datagrams from that place only.

### `UdpSocket.prototype.joinMulticast`

```ts
joinMulticast(group: string, iface?: string): void;
```

Gets the datagrams of a group. `iface` is the address of an interface for an IPv4 group, and its name or its number
for an IPv6 one; without it the system chooses.

### `UdpSocket.prototype.leaveMulticast`

```ts
leaveMulticast(group: string, iface?: string): void;
```

Leaves the group that `joinMulticast` joined with the same arguments.

### `UdpSocket.prototype.setBroadcast`

```ts
setBroadcast(on: boolean): void;
```

Whether it may send to a broadcast address; without it that gives `EACCES`.

### `UdpSocket.prototype.setTtl`

```ts
setTtl(ttl: i32): void;
```

How many hops its datagrams may take, from 1 to 255. Another number gives `EINVAL`.

### `UdpSocket.prototype.localAddr`

```ts
readonly localAddr: SocketAddr;
```

The address and the port that the system gave.

### `UdpSocket.prototype.close`

```ts
close(): void;
```

The `recv` that waits fails with `EBADF`, and so does every operation after it. Closing twice does nothing.

### `TlsClientOptions`

```ts
interface TlsClientOptions {
  ca?: string | Bytes;
  cert?: string | Bytes;
  key?: string | Bytes;
  alpn?: string[];
  servername?: string;
  minVersion?: "1.2" | "1.3";
  insecureSkipVerify?: boolean;
  ocsp?: "stapled" | "required" | "off";
  crl?: string | Bytes;
  timeout?: Duration;
}
```

`ca`, `cert`, `key` and `crl` are PEM. The certificate of the server is checked against the roots of `rt-roots`, or
against `ca` alone when it is given. `cert`, with its chain, and `key` are for a server that asks for them. `servername` is
the name that the server is asked for and that its certificate has to have, without the zone of an address. Each name of
`alpn` has from 1 to 255 bytes. `minVersion` is `"1.2"` by default. After
`timeout` the operation fails with `ETIMEDOUT`.

`insecureSkipVerify` accepts any certificate. A development build does it when the program asks. Any other refuses it
with `ERR_TLS_CONFIG` unless the environment has `RT_ALLOW_INSECURE_TLS=1`.

`ocsp` says what to do with the OCSP response of the server. The client never asks the CA itself.

| `ocsp` | Asks for the response | No response, or one that says unknown | Response that says revoked or does not check |
| --- | --- | --- | --- |
| `"stapled"` (default) | yes | goes on; `ERR_TLS_CERT` if the certificate is must-staple | `ERR_TLS_CERT` |
| `"required"` | yes | `ERR_TLS_CERT` | `ERR_TLS_CERT` |
| `"off"` | no | goes on | not asked for |

When `crl` is given, every certificate of the path below the root needs a current CRL of its issuer: `ERR_TLS_CERT` when it
is revoked or no CRL covers it.

### `tls.connect`

```ts
function connect(host: string, port: i32, options?: TlsClientOptions): Promise<TlsStream>;
```

Connects as `tcp.connect` and starts TLS. `servername` is `host` by default, and `timeout` counts for both steps. Each core
keeps the sessions of the servers that it has spoken with, and a later connection with the same options resumes them.

A certificate that is not accepted gives `ERR_TLS_CERT`, any other failure of the handshake `ERR_TLS_HANDSHAKE`, and a
certificate, a key or a CRL of the options that cannot be read `ERR_TLS_CONFIG`.

### `tls.upgrade`

```ts
function upgrade(stream: TcpStream, options?: TlsClientOptions): Promise<TlsStream>;
```

Starts TLS on a connection that is open, as STARTTLS does. The connection belongs to the `TlsStream` from then on: `stream`
is closed for the program, also when the handshake fails. What `stream` had read and
nobody had taken is lost, so it cannot pass for something that came with TLS. Without `servername` the certificate has to
have the address of the other side.

### `tls.accept`

```ts
function accept(stream: TcpStream, config: TlsServerConfig, options?: { timeout?: Duration }): Promise<TlsStream>;
```

The side of the server on a connection that a listener gave, with the errors of `tls.connect`. `stream` ends as in
`tls.upgrade`.

### `TlsStream`

```ts
class TlsStream { readonly localAddr: SocketAddr; readonly remoteAddr: SocketAddr }
```

It has the methods `read`, `write`, `setNoDelay`, `setKeepAlive`, `shutdown`, `close` and `[Symbol.asyncDispose]` of
`TcpStream`. The end of the other side is the end of `read` when it comes with `close_notify`. A connection that ends
without it may have lost data on the way, so `read` fails with `ECONNRESET`. An alert of the other side after the handshake,
as that of a server that does not accept the certificate of the client in TLS 1.3, gives `ERR_TLS_HANDSHAKE`.

### `tls.serverConfig`

```ts
function serverConfig(options: { cert: string | Bytes; key: string | Bytes; alpn?: string[]; clientCa?: string | Bytes; requireClientCert?: boolean; clientCrl?: string | Bytes; ocspResponse?: Bytes; minVersion?: "1.2" | "1.3" }): TlsServerConfig;
```

`cert` has the chain, the certificate of the server first. `alpn` goes in order of preference. With `clientCa` the clients
are asked for a certificate, and with `requireClientCert` they need one. `clientCrl` counts for them as `crl` in
`TlsClientOptions`; without it their revocation is not checked. `ocspResponse` is the DER response stapled for the clients
that ask. Input that cannot be read, a key of another certificate and `requireClientCert` without `clientCa` give
`ERR_TLS_CONFIG`.

### `TlsServerConfig.prototype.reload`

```ts
reload(options: { cert: string | Bytes; key: string | Bytes; ocspResponse?: Bytes }): void;
```

Changes the certificate for the handshakes that start later, without touching the open connections. It counts on every core:
the configurations made with the same options are one, so a module that makes its own in each core reloads them all with one
call, and one made afterwards with the first options has the new certificate too.

### `TlsStream.prototype.alpnProtocol`

```ts
readonly alpnProtocol: string | null;
```

The protocol that both sides chose, or `null` when there was no choice.

### `TlsStream.prototype.peerCertificate`

```ts
readonly peerCertificate: Certificate | null;
```

The certificate of the other side; `null` in a server whose client gave none.

### `Certificate`

```ts
interface Certificate { readonly subject: string; readonly issuer: string; readonly validFrom: Timestamp; readonly validTo: Timestamp; readonly subjectAltNames: string[]; readonly raw: Bytes }
```

`subject` and `issuer` are as in RFC 4514. A name of `subjectAltNames` starts with its kind, as in Node: `DNS:`,
`IP Address:`, `email:` or `URI:`; those of other kinds are only in `raw`, which is the DER.

### `TlsStream.prototype.protocolVersion`

```ts
readonly protocolVersion: "TLSv1.2" | "TLSv1.3";
```

The version of the connection.

### `dns.lookup`

```ts
function lookup(host: string, options?: { family?: 4 | 6 | 0; all?: boolean }): Promise<string[]>;
```

The addresses of `host`, IPv4 first. An address gives itself. `localhost` and the names under it are of the machine and
reach no server. The others are looked for in `/etc/hosts` and then in the DNS, where a short name is tried with the
`search` list of `/etc/resolv.conf`, whose changes count within five seconds. Each core keeps the answers for their TTL,
one day at most, and the absence of a name for the time that its zone says, one hour at most.

A name outside ASCII is given in its `xn--` form. A name that is not there gives `ERR_DNS_NOTFOUND`. When every server
fails or does not answer in time the error is `ERR_DNS_NO_SERVER`, also for the functions below. With `all: false` there is
only the first address.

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

The `AAAA` records.

### `dns.resolveCname`

```ts
function resolveCname(host: string): Promise<string[]>;
```

The name that the `CNAME` record gives to `host`.

### `dns.resolveMx`

```ts
function resolveMx(host: string): Promise<{ exchange: string; priority: i32 }[]>;
```

The `MX` records, in the order of the answer.

### `dns.resolveTxt`

```ts
function resolveTxt(host: string): Promise<string[][]>;
```

The texts of each `TXT` record. Bytes that are not UTF-8 are U+FFFD.

### `dns.resolveSrv`

```ts
function resolveSrv(name: string): Promise<{ name: string; port: i32; priority: i32; weight: i32 }[]>;
```

The `SRV` records. `name` has the service and the protocol, as `_sip._tcp.example.com`.

### `dns.reverse`

```ts
function reverse(ip: string): Promise<string[]>;
```

The names of an address, from its `PTR` records.

### `unix.connect`

```ts
function connect(path: string): Promise<TcpStream>;
```

Unix domain stream sockets share the `TcpStream` API. `localAddr` and `remoteAddr` have the path as `address`, empty
for a side without one, and port 0. A path of more than 107 bytes gives `ENAMETOOLONG`, and one that is empty or has a zero
byte gives `EINVAL`, here and in `unix.listen`.

### `unix.listen`

```ts
function listen(path: string): TcpListener;
```

One listener on core 0, connections spread to cores by round robin. A file that exists already gives `EADDRINUSE`.
`close` removes the file.

### `ip.isIP`

```ts
function isIP(s: string): 0 | 4 | 6;
```

4 or 6 for the text of an address, and 0 for another text. The numbers of an IPv4 address are decimal, without a zero before
them. An IPv6 address may end with an IPv4 one and may have a zone, as `fe80::1%eth0`.

### `ip.parse`

```ts
function parse(s: string): IpAddr;
```

The address in its shortest form (RFC 5952) and its family. An IPv6 address keeps its zone. For another text it throws a
`TypeError` with `ERR_INVALID_IP_ADDRESS`, here and in the next two functions.

### `ip.inCidr`

```ts
function inCidr(addr: string, cidr: string): boolean;
```

Whether the address is in the block, as `10.0.0.0/8` or `fc00::/7`. An IPv4 address is the same as the one of IPv6 that has
it, as `::ffff:10.0.0.1`. Zones do not count.

### `ip.isPrivate`

```ts
function isPrivate(addr: string): boolean;
```

Whether the address is in one of the blocks of RFC 1918 and RFC 4193, or is a loopback or link-local one.

### `IpAddr`

```ts
interface IpAddr { readonly address: string; readonly family: 4 | 6 }
```

What `ip.parse` gives.

### `SocketAddr`

```ts
interface SocketAddr { address: string; port: i32; family: 4 | 6 | "unix" }
```

An address and a port, or a socket of the Unix domain, whose `address` is its path.

### `NetError`

```ts
class NetError extends Error { code: string; syscall: string }
```

`code` is the POSIX name (`ECONNREFUSED`, `ETIMEDOUT`, `EHOSTUNREACH`…) or one of `ERR_DNS_NOTFOUND`, `ERR_DNS_NO_SERVER`,
`ERR_TLS_CONFIG`, `ERR_TLS_HANDSHAKE`, `ERR_TLS_CERT` and `ERR_TLS_KEY_LIMIT`. `syscall` is the operation that failed, as `connect`.
