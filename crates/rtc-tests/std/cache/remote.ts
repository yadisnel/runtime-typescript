// The values that the processes share in Redis, with a server of the program that keeps texts.
import { cache } from "rt:cache";
import { tcp, type TcpStream } from "rt:net";
import { redis } from "rt:redis";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

interface Person {
  name: string;
  age: i32;
}

const lines: string[] = [];
/** What the server has. Each character is a byte. */
const values = new Map<string, string>();
/** The commands that it got since the last time. */
let commands: string[] = [];

function answer([name = "", key = "", value = "", ...options]: string[]): string {
  if (name === "HELLO") {
    return "%1\r\n$5\r\nproto\r\n:3\r\n";
  }
  commands.push([name, key, ...options].join(" "));
  switch (name) {
    case "SET":
      if (options.includes("NX") && values.has(key)) {
        return "_\r\n";
      }
      values.set(key, value);
      return "+OK\r\n";
    case "DEL":
      return `:${values.delete(key) ? 1 : 0}\r\n`;
    case "GET": {
      const found = values.get(key);
      return found === undefined ? "_\r\n" : `$${found.length}\r\n${found}\r\n`;
    }
    default:
      return "-ERR another command\r\n";
  }
}

/** The words of each whole command that `text` starts with, and what is left. */
function parsed(text: string): { all: string[][]; rest: string } {
  const all: string[][] = [];
  let rest = text;
  for (;;) {
    const head = /^\*(\d+)\r\n/.exec(rest);
    if (head === null) {
      return { all, rest };
    }
    let at = head[0].length;
    const words: string[] = [];
    while (words.length < Number(head[1])) {
      const size = /^\$(\d+)\r\n/.exec(rest.slice(at));
      if (size === null) {
        return { all, rest };
      }
      const start = at + size[0].length;
      const end = start + Number(size[1]);
      if (rest.length < end + 2) {
        return { all, rest };
      }
      words.push(rest.slice(start, end));
      at = end + 2;
    }
    all.push(words);
    rest = rest.slice(at);
  }
}

async function serve(stream: TcpStream): Promise<void> {
  let text = "";
  for (let data = await stream.read(); data !== null; data = await stream.read()) {
    text += Array.from(data.toUint8Array(), (byte) => String.fromCharCode(byte)).join("");
    const { all, rest } = parsed(text);
    text = rest;
    const answers = all.map(answer).join("");
    await stream.write(Uint8Array.from(answers, (char) => char.charCodeAt(0)));
  }
  await stream.close();
}

function tell(name: string, value: unknown): void {
  lines.push(`${name}: ${value === undefined ? "undefined" : JSON.stringify(value)} [${commands.join(", ")}]`);
  commands = [];
}

export async function run(): Promise<string> {
  const listener = tcp.listen("127.0.0.1", 0);
  const served = listener.accept().then(serve);
  const client = redis.connect(`redis://127.0.0.1:${listener.localAddr.port}`, { poolSize: 1 });
  const people = cache.redis<Person>(client, { prefix: "person:", ttl: Duration.minutes(5) });

  tell("nobody", await people.get("ana"));
  await people.set("ana", { name: "Ána", age: 30 });
  tell("kept", await people.get("ana"));
  await people.set("eva", { name: "Eva", age: 2 }, Duration.seconds(7));
  tell("with its own time", await people.get("eva"));

  let loads: i32 = 0;
  const load = async (): Promise<Person> => {
    loads += 1;
    return { name: "Leo", age: loads };
  };
  const both = await Promise.all([people.getOrLoad("leo", load), people.getOrLoad("leo", load)]);
  tell("loaded once", both);
  tell("near", await people.getOrLoad("leo", load));
  await sleep(Duration.millis(1001));
  tell("from the server", await people.getOrLoad("leo", load));
  await people.delete("leo");
  tell("loaded again", await people.getOrLoad("leo", load));

  values.set("person:old", "a text of another version");
  tell("another type", await people.get("old"));
  tell("another type is loaded", await people.getOrLoad("old", load, Duration.millis(10)));

  // What somebody writes while a value loads says more than that value.
  const during = (write: () => Promise<void>) => async (): Promise<Person> => {
    await write();
    return { name: "Late", age: 0 };
  };
  await people.getOrLoad("sam", during(() => people.set("sam", { name: "Sam", age: 1 })));
  tell("set meanwhile", await people.get("sam"));
  await people.getOrLoad("kim", during(() => people.delete("kim")));
  tell("deleted meanwhile", await people.get("kim"));
  const other = cache.redis<Person>(client, { prefix: "person:", ttl: Duration.minutes(5) });
  await people.getOrLoad("lia", during(() => other.set("lia", { name: "Lía", age: 1 })));
  tell("set by another", await people.get("lia"));

  await client.close();
  await served;
  listener.close();
  return lines.join("\n");
}
