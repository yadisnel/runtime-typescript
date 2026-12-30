// What `rt jobs` asks the process that runs (044 `contracts/api-jobs.md`): a line for each connection to a socket in a
// folder that only the user of the process opens, and an answer in JSON.

import { readDir } from "../fs/dir.ts";
import { chmod, mkdir, remove } from "../fs/file.ts";
import { join } from "../fs/path.ts";
import { logger } from "../log/mod.ts";
import type { TcpStream } from "../net/stream.ts";
import { connect, listen } from "../net/unix.ts";
import { crypto } from "../web/crypto.ts";
import { detached } from "./native.ts";
import { textOf } from "./record.ts";

const FOLDER = "run";
const SOCKET = ".sock";
const OWNER_ONLY = 0o700;
/** A path of the Unix domain has 104 bytes or a few more, so the name is short. */
const NAME_LENGTH = 8;
/** What a question may have at most. */
const LONGEST = 4096;

/** What answers a question, in JSON. */
type Answers = (question: string) => Promise<string>;

/** Takes away the sockets of the processes that ended without doing it. */
async function clean(folder: string): Promise<void> {
  for await (const { name } of readDir(folder)) {
    const path = join(folder, name);
    if (name.endsWith(SOCKET) && !(await isAlive(path))) {
      await remove(path, { force: true });
    }
  }
}

async function isAlive(path: string): Promise<boolean> {
  try {
    await (await connect(path)).close();
    return true;
  } catch {
    return false;
  }
}

/** The first line that comes. */
async function questionOf(stream: TcpStream): Promise<string> {
  let question = "";
  while (!question.includes("\n") && question.length <= LONGEST) {
    const more = await stream.read();
    if (more === null) {
      break;
    }
    question += more.toText();
  }
  return question.split("\n")[0] ?? "";
}

async function talk(stream: TcpStream, answers: Answers): Promise<void> {
  try {
    const question = await questionOf(stream);
    let answer = "";
    try {
      answer = await answers(question);
    } catch (error) {
      answer = JSON.stringify({ error: textOf(error) });
    }
    await stream.write(`${answer}\n`);
  } catch (error) {
    logger("jobs").debug("Who asked about the jobs has gone", { error: textOf(error) });
  } finally {
    await stream.close();
  }
}

/** Answers what comes to a socket of its own under `storage`, for as long as the process lives. */
export async function openConsole(storage: string, answers: Answers): Promise<void> {
  const folder = join(storage, FOLDER);
  await mkdir(folder, { recursive: true });
  // Before the socket is there, which has the usual permissions.
  await chmod(folder, OWNER_ONLY);
  await clean(folder);
  const name = crypto.randomUUID().slice(0, NAME_LENGTH);
  for await (const stream of listen(join(folder, name + SOCKET))) {
    detached(talk(stream, answers));
  }
}
