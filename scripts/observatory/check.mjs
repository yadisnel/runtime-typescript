// What the HTTP Observatory of Mozilla says of the home page of a server of this machine: its grade is A+, and each of
// its tests passes. The scanner runs here, and speaks with nobody but that server.
//
//   node check.mjs <port of http> <port of https>
//
// It prints the grade and a line for each test that does not pass. Exit status: 0 when everything is right, or 1.

import { pathToFileURL } from "node:url";

import { scan } from "@mdn/mdn-http-observatory";

const BEST = "A+";
// The scanner takes no name without a dot, such as `localhost`.
const HOST = "127.0.0.1";

/** What the scanner finds in the home page of the server with these ports. */
export function look(httpPort, httpsPort) {
  return scan({ hostname: HOST, port: undefined, path: "/" }, { httpPort, httpsPort });
}

/** What is wrong in a result of the scanner. */
export function wrongIn({ scan: { grade, score }, tests }) {
  const failures = Object.entries(tests).filter(([, { pass }]) => !pass);
  const failed = failures.map(([name, { result }]) => `${name}: ${result}`);
  return grade === BEST ? failed : [`${grade}, with ${score}`, ...failed];
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [httpPort, httpsPort] = process.argv.slice(2).map(Number);
  if (!(httpPort > 0 && httpsPort > 0)) {
    console.error("usage: node check.mjs <port of http> <port of https>");
    process.exit(2);
  }
  const found = await look(httpPort, httpsPort);
  console.log(`grade ${found.scan.grade}, with ${found.scan.score}`);
  const wrong = wrongIn(found);
  wrong.forEach((line) => console.error(`wrong: ${line}`));
  process.exitCode = wrong.length === 0 ? 0 : 1;
}
