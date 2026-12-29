// The exports of `rt:net` as its contracts declare them, for the programs of the suites until `std/net` exists.

import type { Bytes } from "rt:bytes";
import type { Duration, Timestamp } from "rt:time";

export interface SocketAddr { address: string; port: i32; family: 4 | 6 | "unix" }

export declare class NetError extends Error { code: string; syscall: string }

export declare class TcpListener {
  private constructor();
  accept(): Promise<TcpStream>;
  readonly localAddr: SocketAddr;
  close(): void;
}

export declare class TcpStream {
  private constructor();
  read(buf?: Uint8Array): Promise<Bytes | null>;
  write(data: Bytes | Uint8Array | string): Promise<void>;
  readonly readable: ReadableStream<Uint8Array>;
  readonly writable: WritableStream<Uint8Array>;
  setNoDelay(on: boolean): void;
  setKeepAlive(idle: Duration | null): void;
  readonly localAddr: SocketAddr;
  readonly remoteAddr: SocketAddr;
  shutdown(how: "read" | "write" | "both"): void;
  close(): Promise<void>;
}

export declare class UdpSocket {
  private constructor();
  send(data: Bytes | Uint8Array, host: string, port: i32): Promise<void>;
  recv(): Promise<{ data: Bytes; from: SocketAddr }>;
  connect(host: string, port: i32): Promise<void>;
  joinMulticast(group: string, iface?: string): void;
  leaveMulticast(group: string, iface?: string): void;
  setBroadcast(on: boolean): void;
  setTtl(ttl: i32): void;
  readonly localAddr: SocketAddr;
  close(): void;
}

export interface TlsClientOptions { ca?: string | Bytes; cert?: string | Bytes; key?: string | Bytes; alpn?: string[]; servername?: string; minVersion?: "1.2" | "1.3"; insecureSkipVerify?: boolean; ocsp?: "stapled" | "required" | "off"; crl?: string | Bytes; timeout?: Duration; }

export interface Certificate { readonly subject: string; readonly issuer: string; readonly validFrom: Timestamp; readonly validTo: Timestamp; readonly subjectAltNames: string[]; readonly raw: Bytes }

export declare class TlsServerConfig {
  reload(options: { cert: string | Bytes; key: string | Bytes; ocspResponse?: Bytes }): void;
}

export declare class TlsStream {
  readonly localAddr: SocketAddr;
  readonly remoteAddr: SocketAddr;
  readonly alpnProtocol: string | null;
  readonly peerCertificate: Certificate | null;
  readonly protocolVersion: "TLSv1.2" | "TLSv1.3";
}

export declare const tcp: {
  connect(host: string, port: i32, options?: { timeout?: Duration; noDelay?: boolean; keepAlive?: Duration; signal?: AbortSignal; localAddress?: string }): Promise<TcpStream>;
  listen(address: string, port: i32, options?: { backlog?: i32; steer?: "cpu" | "hash" }): TcpListener;
};

export declare const udp: {
  bind(address: string, port: i32, options?: { reusePort?: boolean; broadcast?: boolean }): UdpSocket;
};

export declare const tls: {
  connect(host: string, port: i32, options?: TlsClientOptions): Promise<TlsStream>;
  upgrade(stream: TcpStream, options?: TlsClientOptions): Promise<TlsStream>;
  accept(stream: TcpStream, config: TlsServerConfig, options?: { timeout?: Duration }): Promise<TlsStream>;
  serverConfig(options: { cert: string | Bytes; key: string | Bytes; alpn?: string[]; clientCa?: string | Bytes; requireClientCert?: boolean; clientCrl?: string | Bytes; ocspResponse?: Bytes; minVersion?: "1.2" | "1.3" }): TlsServerConfig;
};

export declare const dns: {
  lookup(host: string, options?: { family?: 4 | 6 | 0; all?: boolean }): Promise<string[]>;
  resolve4(host: string): Promise<{ address: string; ttl: i32 }[]>;
  resolve6(host: string): Promise<{ address: string; ttl: i32 }[]>;
  resolveCname(host: string): Promise<string[]>;
  resolveMx(host: string): Promise<{ exchange: string; priority: i32 }[]>;
  resolveTxt(host: string): Promise<string[][]>;
  resolveSrv(name: string): Promise<{ name: string; port: i32; priority: i32; weight: i32 }[]>;
  reverse(ip: string): Promise<string[]>;
};

export declare const unix: {
  connect(path: string): Promise<TcpStream>;
  listen(path: string): TcpListener;
};

export declare const ip: {
  isIP(s: string): 0 | 4 | 6;
  parse(s: string): IpAddr;
  inCidr(addr: string, cidr: string): boolean;
  isPrivate(addr: string): boolean;
};

// What the contracts name and do not declare.

export interface IpAddr { readonly address: string; readonly family: 4 | 6 }
