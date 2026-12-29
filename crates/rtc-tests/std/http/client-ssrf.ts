// @http
// The destinations that the client refuses (034 FR-009, SC-004): no request reaches an address that is not public, however
// its URL writes it, also after a redirect.
import { httpClient, type OutboundPolicy } from "rt:http";
import { NetError } from "rt:net";

const SERVER = "http://127.0.0.1:8080";

/** Hosts of this machine, private networks, links and the metadata of the clouds, in each form that a URL takes. */
const HOSTS = [
  "127.0.0.1",
  "127.1",
  "2130706433",
  "0x7f000001",
  "0x7f.1",
  "0177.0.0.1",
  "017700000001",
  "0",
  "0.0.0.0",
  "10.0.0.1",
  "167772161",
  "172.16.0.1",
  "172.31.255.255",
  "192.168.1.1",
  "100.64.0.1",
  "169.254.169.254",
  "2852039166",
  "0xa9fea9fe",
  "0251.0376.0251.0376",
  "１２７.0.0.1",
  "127。0。0。1",
  "%31%32%37.0.0.1",
  "224.0.0.1",
  "255.255.255.255",
  "[::]",
  "[::1]",
  "[::ffff:127.0.0.1]",
  "[::ffff:a9fe:a9fe]",
  "[::127.0.0.1]",
  "[64:ff9b::10.0.0.1]",
  "[2002:7f00:1::]",
  "[fc00::1]",
  "[fd00:ec2::254]",
  "[fe80::1]",
  "[ff02::1]",
  "localhost",
  "LOCALHOST",
  "localhost.",
];

async function codeOf(asked: Promise<Response>): Promise<string> {
  try {
    const answer = await asked;
    return `status ${answer.status}`;
  } catch (error) {
    return error instanceof NetError ? error.code : "another error";
  }
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const closed = httpClient({ proxy: null, retry: { attempts: 1 } });
  // The server of the test is right for this one, and nothing else that is not public.
  const policy: OutboundPolicy = { allowPrivate: false, allow: ["127.0.0.1/32"], deny: [], strict: false };
  const open = httpClient({ proxy: null, retry: { attempts: 1 }, policy });
  for (const host of HOSTS) {
    lines.push(`${host}: ${await codeOf(closed.get(`http://${host}:8080/a`))}`);
  }
  for (const host of ["10.0.0.1", "0xa9fea9fe", "[::ffff:10.0.0.1]", "[fd00:ec2::254]", "2130706434"]) {
    lines.push(`to ${host}: ${await codeOf(open.get(`${SERVER}/to/302?http://${host}/a`))}`);
  }
  lines.push(`to the server: ${await codeOf(open.get(`${SERVER}/to/302?/a`))}`);
  return lines.join("\n");
}
