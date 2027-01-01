// Connections over TCP and in the Unix domain, datagrams, and their errors.
import { Bytes } from "rt:bytes";
import { path, tempDir } from "rt:fs";
import { dns, NetError, tcp, type TcpListener, type TcpStream, udp, unix } from "rt:net";
import { Duration } from "rt:time";

const lines: string[] = [];

/** Says what one side sends through the other. */
async function talk(name: string, client: TcpStream, listener: TcpListener): Promise<void> {
  const server = await listener.accept();
  await client.write("hello");
  lines.push(`${name} ${(await server.read())?.toText()}`);
  await server.write(Bytes.from("a longer answer"));
  const room = new Uint8Array(8);
  lines.push(`${(await client.read(room))?.toText()} ${room[0]} ${(await client.read())?.toText()}`);
  client.shutdown("write");
  lines.push(`${await server.read()} ${await server.read()}`);
  await server.close();
  lines.push(`${await client.read()}`);
  await client.close();
  await client.close();
  listener.close();
}

async function failure(name: string, action: () => Promise<unknown>): Promise<void> {
  try {
    await action();
    lines.push(`${name} no error`);
  } catch (error) {
    const known = error instanceof NetError;
    lines.push(`${name} ${known ? `${error.name} ${error.code} ${error.syscall}` : "another error"}`);
  }
}

export async function run(): Promise<string> {
  const listener = tcp.listen("127.0.0.1", 0);
  const { address, family, port } = listener.localAddr;
  lines.push(`${address} ${family} ${port > 0}`);
  const client = await tcp.connect("localhost", port, { timeout: Duration.seconds(5), noDelay: true });
  lines.push(`${client.remoteAddr.port === port} ${client.localAddr.address} ${client.remoteAddr.family}`);
  client.setNoDelay(false);
  await talk("tcp", client, listener);
  await failure("closed", () => client.write("late"));
  await failure("closed", async () => client.setNoDelay(true));
  await failure("refused", () => tcp.connect("127.0.0.1", port));
  await failure("name", () => tcp.connect("a name", 80));
  try {
    await tcp.connect("127.0.0.1", port, { signal: AbortSignal.abort(new RangeError("enough")) });
  } catch (error) {
    lines.push(`${error instanceof RangeError ? error.message : "another error"}`);
  }
  await failure("listen", async () => tcp.listen("not an address", 80));
  try {
    tcp.listen("127.0.0.1", 70000);
  } catch (error) {
    lines.push(`${error instanceof RangeError ? error.message : "another error"}`);
  }

  {
    await using folder = await tempDir("rt-net-");
    const file = path.join(folder.path, "socket");
    const local = unix.listen(file);
    lines.push(`${local.localAddr.family} ${local.localAddr.port} ${local.localAddr.address === file}`);
    await talk("unix", await unix.connect(file), local);
    await failure("gone", () => unix.connect(file));
  }

  {
    using taking = tcp.listen("127.0.0.1", 0);
    await using from = await tcp.connect("127.0.0.1", taking.localAddr.port);
    await using to = await taking.accept();
    const echoed = to.readable.pipeTo(to.writable);
    const writer = from.writable.getWriter();
    await writer.write(new TextEncoder().encode("through "));
    await writer.write(new TextEncoder().encode("streams"));
    await writer.close();
    lines.push(`${await new Response(from.readable).text()} ${from.readable === from.readable}`);
    await echoed;
  }

  {
    using taking = tcp.listen("127.0.0.1", 0);
    await using from = await tcp.connect("127.0.0.1", taking.localAddr.port);
    await using to = await taking.accept();
    await from.write("abcdef");
    await from.close();
    const parts = [to.read(new Uint8Array(2)), to.read(new Uint8Array(3)), to.read(), to.read()];
    lines.push((await Promise.all(parts)).map((part) => part?.toText() ?? "end").join(" "));
  }

  const one = udp.bind("127.0.0.1", 0);
  const other = udp.bind("127.0.0.1", 0, { broadcast: true });
  await one.send(Bytes.from("datagram"), "127.0.0.1", other.localAddr.port);
  const got = await other.recv();
  lines.push(`${got.data.toText()} ${got.from.address} ${got.from.port === one.localAddr.port}`);
  await other.connect("127.0.0.1", one.localAddr.port);
  other.setTtl(4);
  other.setBroadcast(false);
  await other.send(new Uint8Array(0), "127.0.0.1", one.localAddr.port);
  lines.push(`${(await one.recv()).data.length}`);
  one.joinMulticast("224.0.0.251", "127.0.0.1");
  one.leaveMulticast("224.0.0.251", "127.0.0.1");
  await failure("group", async () => one.joinMulticast("10.0.0.1"));
  one.close();
  other.close();
  await failure("closed", () => one.recv());

  lines.push(`${await dns.lookup("localhost", { family: 4 })} ${await dns.lookup("::1")}`);
  lines.push(`${await dns.lookup("api.localhost", { all: false })}`);
  await failure("dns", () => dns.lookup("no spaces"));
  return lines.join("\n");
}
