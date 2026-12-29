// `ip` of `rt:net` (032 FR-001), whose results are those of `node:net` and of the texts of `URL`.
import { ip } from "rt:net";

const lines: string[] = [];

const TEXTS = [
  "1.2.3.4", "255.255.255.255", "256.1.1.1", "01.2.3.4", "1.2.3", "1.2.3.4.5", "", "::", "::1", "1::", "1:2:3:4:5:6:7:8",
  "1:2:3:4:5:6:7::", "1:2:3:4:5:6:7:8::", "1::2::3", ":::", "2001:DB8:0:0:1:0:0:1", "0:0:1:0:0:0:0:0", "1:0:2:3:4:5:6:7",
  "::ffff:10.0.0.1", "::ffff:a00:1", "64:ff9b::1.2.3.4", "1.2.3.4::", "::1.2.3", "fe80::1%eth0", "fe80::1%", "1.2.3.4%a", "12345::",
  "::g", "a:b",
];

const BLOCKS: readonly [string, string][] = [
  ["10.1.2.3", "10.0.0.0/8"], ["11.1.2.3", "10.0.0.0/8"], ["192.168.1.129", "192.168.1.128/25"],
  ["192.168.1.127", "192.168.1.128/25"], ["1.2.3.4", "0.0.0.0/0"], ["1.2.3.4", "1.2.3.4/32"], ["::ffff:10.0.0.1", "10.0.0.0/8"],
  ["10.0.0.1", "::ffff:10.0.0.0/104"], ["10.0.0.1", "::/0"], ["::1", "10.0.0.0/8"], ["fdff::1", "fc00::/7"], ["fe00::1", "fc00::/7"],
  ["2001:db8:ffff::", "2001:db8::/33"], ["2001:db8:7fff::", "2001:db8::/33"],
];

const PRIVATE = [
  "10.0.0.1", "172.15.0.1", "172.16.0.1", "172.31.255.255", "172.32.0.1", "192.168.0.1", "127.0.0.1", "169.254.1.1", "8.8.8.8",
  "::1", "::2", "fc00::1", "fe80::1%en0", "febf::1", "fec0::1", "::ffff:192.168.0.1", "2001:4860::8888",
];

function tried(action: () => string): string {
  try {
    return action();
  } catch (error) {
    return error instanceof TypeError ? `${error.code}` : "another error";
  }
}

export function run(): string {
  for (const text of TEXTS) {
    lines.push(`${text} ${ip.isIP(text)} ${tried(() => {
      const { address, family } = ip.parse(text);
      return `${address} ${family}`;
    })}`);
  }
  for (const [address, block] of BLOCKS) {
    lines.push(`${address} ${block} ${ip.inCidr(address, block)}`);
  }
  for (const block of ["10.0.0.0", "10.0.0.0/33", "10.0.0.0/", "10.0.0.0/-1", "10.0.0.0/08", "::/129", "a/1"]) {
    lines.push(`${block} ${tried(() => `${ip.inCidr("10.0.0.1", block)}`)}`);
  }
  lines.push(PRIVATE.filter((address) => ip.isPrivate(address)).join(" "));
  lines.push(tried(() => `${ip.isPrivate("localhost")}`));
  return lines.join("\n");
}
