// The mail server of the tests, which keeps what the application sends. The application reads its address when it sends.
import { HashMap } from "rt:collections";
import { tcp, type TcpStream } from "rt:net";

const END = "\r\n.\r\n";

/** The messages that the application has sent since the test began, as they go to a mail server. */
export const sent: string[] = [];

/** Answers one client (RFC 5321), which waits for each answer before it goes on. */
async function serve(client: TcpStream): Promise<void> {
  await client.write("220 localhost\r\n");
  let text = "";
  let isMessage = false;
  for (let part = await client.read(); part !== null; part = await client.read()) {
    text += part.toText();
    if (!text.endsWith(isMessage ? END : "\r\n")) {
      continue;
    }
    if (isMessage) {
      sent.push(text.slice(0, -END.length));
    }
    isMessage = !isMessage && text.startsWith("DATA");
    await client.write(isMessage ? "354 Go on\r\n" : "250 It is well\r\n");
    text = "";
  }
}

/** The listener and the clients, which last as long as the process. */
const serving: Promise<unknown>[] = [];
let port = 0;

function start(): void {
  const listener = tcp.listen("127.0.0.1", 0);
  port = listener.localAddr.port;
  const accept = async (): Promise<void> => {
    for await (const client of listener) {
      serving.push(Promise.allSettled([serve(client)]));
    }
  };
  serving.push(accept());
}

/** The variables with which the application sends its mail here. */
export function posted(): HashMap<string, string> {
  if (port === 0) {
    start();
  }
  sent.splice(0);
  return new HashMap([["SMTP_HOST", "127.0.0.1"], ["SMTP_PORT", String(port)]]);
}
