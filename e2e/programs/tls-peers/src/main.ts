// The two sides of TLS against OpenSSL. `PART` says which one it is, and the other variables have its certificates.
import { env } from "rt:config";
import { NetError, tcp, type TcpStream, tls, type TlsClientOptions, type TlsStream } from "rt:net";
import { i32 } from "rt:num";
import { Duration } from "rt:time";

const NAME = "rt.test";
const PROTOCOLS = ["h2", "http/1.1"];
const HERE = "127.0.0.1";
const minVersion = env.get("MIN_VERSION") === "1.3" ? "1.3" : "1.2";

/** The next line of the other side, or what came of it before the end. */
async function lineOf(stream: TlsStream): Promise<string> {
  let text = "";
  while (!text.endsWith("\n")) {
    const piece = await stream.read();
    if (piece === null) {
      break;
    }
    text += piece.toText();
  }
  return text.trimEnd();
}

function shown(stream: TlsStream): string {
  const { protocolVersion, alpnProtocol, peerCertificate } = stream;
  return `${protocolVersion} ${alpnProtocol ?? "null"} ${peerCertificate?.subject ?? "nobody"}`;
}

function codeOf(error: unknown): string {
  return error instanceof NetError ? error.code : String(error);
}

/** A connection without TLS that the system asks whether it lives. */
async function opened(port: i32): Promise<TcpStream> {
  const plain = await tcp.connect(HERE, port);
  plain.setKeepAlive(Duration.millis(1500));
  return plain;
}

async function client(): Promise<string> {
  const cert = env.get("CERT");
  const key = env.get("KEY");
  const port = i32.parse(env.require("PORT"));
  const options: TlsClientOptions = {
    ca: env.require("CA"),
    ...(cert === undefined || key === undefined ? {} : { cert, key }),
    alpn: PROTOCOLS,
    servername: NAME,
    minVersion,
  };
  // With `UPGRADE` the connection is open before TLS starts on it.
  await using stream = env.get("UPGRADE") === undefined
    ? await tls.connect(HERE, port, options)
    : await tls.upgrade(await opened(port), options);
  stream.setNoDelay(false);
  stream.setKeepAlive(null);
  await stream.write("hello\n");
  // OpenSSL gives back the line from its end to its start.
  const answer = await lineOf(stream);
  if (answer === "") {
    return "no answer";
  }
  return `${shown(stream)} ${answer}`;
}

async function answered(stream: TlsStream): Promise<string> {
  const line = await lineOf(stream);
  await stream.write(`${line.toUpperCase()}\n`);
  await stream.close();
  return shown(stream);
}

async function serve(): Promise<void> {
  const clientCa = env.get("CLIENT_CA");
  const config = tls.serverConfig({
    cert: env.require("CERT"),
    key: env.require("KEY"),
    alpn: PROTOCOLS,
    minVersion,
    ...(clientCa === undefined ? {} : { clientCa, requireClientCert: true }),
  });
  const listener = tcp.listen(HERE, 0);
  console.log(listener.localAddr.port);
  for await (const connection of listener) {
    try {
      console.log(await answered(await tls.accept(connection, config)));
    } catch (error) {
      console.log(codeOf(error));
    }
    // The next connections get another certificate, when there is one.
    const cert = env.get("NEXT_CERT");
    const key = env.get("NEXT_KEY");
    if (cert !== undefined && key !== undefined) {
      config.reload({ cert, key });
    }
  }
}

if (env.require("PART") === "server") {
  await serve();
} else {
  try {
    console.log(await client());
  } catch (error) {
    console.log(codeOf(error));
  }
}
