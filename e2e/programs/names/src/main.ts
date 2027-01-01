// What the DNS says of some names, a line for each type of record.
import { dns, NetError } from "rt:net";

const HOST = "host.rt.test";
const DOMAIN = "rt.test";

async function codeOf(action: () => Promise<unknown>): Promise<string> {
  try {
    await action();
    return "no error";
  } catch (error) {
    return error instanceof NetError ? error.code : String(error);
  }
}

const four = await dns.resolve4(HOST);
console.log(four.map(({ address, ttl }) => `${address} ${ttl}`).join(", "));
const six = await dns.resolve6(HOST);
console.log(six.map(({ address, ttl }) => `${address} ${ttl}`).join(", "));
console.log((await dns.resolveCname("alias.rt.test")).join(", "));
const mail = await dns.resolveMx(DOMAIN);
console.log(mail.map(({ exchange, priority }) => `${exchange} ${priority}`).join(", "));
const texts = await dns.resolveTxt(DOMAIN);
console.log(texts.map((parts) => parts.join("|")).join(", "));
const services = await dns.resolveSrv("_nats._tcp.rt.test");
console.log(services.map((s) => `${s.name} ${s.port} ${s.priority} ${s.weight}`).join(", "));
console.log((await dns.reverse("192.0.2.7")).join(", "));
console.log((await dns.lookup(HOST)).toSorted().join(" "));
// A name that is not there, and one that has nothing of the type.
console.log(await codeOf(() => dns.resolve4("missing.rt.test")));
console.log(await codeOf(() => dns.resolveMx(HOST)));
