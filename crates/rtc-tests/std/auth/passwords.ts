// `password`: new hashes, and those of other systems with argon2, bcrypt and scrypt.
import { password } from "rt:auth";
import { CryptoError } from "rt:crypto";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

async function checked(text: string, phc: string): Promise<string> {
  try {
    return `${await password.verify(text, phc)} ${password.needsRehash(phc)}`;
  } catch (error) {
    return error instanceof CryptoError ? `${error.code}: ${error.message}` : "other";
  }
}

// The hash of rust-bcrypt, the vector of RFC 7914, and one that `node:crypto` made.
const BCRYPT = "$2b$04$EGdrhbKUv8Oc9vGiXX0HQOxSg445d458Muh7DAHskb6QbtCvdxcie";
const SCRYPT =
  "$scrypt$ln=14,r=8,p=1$U29kaXVtQ2hsb3JpZGU$cCO9yzr9c0hGHAbNgf046/2o+7qQT44+qbVD9lRdofLVQylVYT8Pz2LUlwUkKpr55h6F3A1lHkDfzwF7RVdYhw";
const ARGON2 =
  "$argon2id$v=19$m=64,t=2,p=2$AAECAwQFBgcICQoLDA0ODw$OAzCbiYJuQKZ20l60Wm1oXyqZByEK1UO4GU3aVPPCfk";

export async function run(): Promise<string> {
  const made = await password.hash("correct horse");
  show(
    "shape",
    /^\$argon2id\$v=19\$m=65536,t=3,p=4\$[A-Za-z0-9+/]{22}\$[A-Za-z0-9+/]{43}$/.test(made),
  );
  show("new", await checked("correct horse", made));
  show("another password", await checked("correct horsf", made));
  show("another salt", made !== (await password.hash("correct horse")));
  show("bcrypt", await checked("correctbatteryhorsestapler", BCRYPT));
  show("bcrypt of another", await checked("correctbatteryhorsestaple", BCRYPT));
  show("bcrypt of php", await checked("correctbatteryhorsestapler", BCRYPT.replace("$2b", "$2y")));
  show("bcrypt with a defect", await checked("a", BCRYPT.replace("$2b", "$2x")));
  show("scrypt", await checked("pleaseletmein", SCRYPT));
  show("scrypt of another", await checked("pleaseletmeout", SCRYPT));
  show("scrypt too large", await checked("a", SCRYPT.replace("ln=14", "ln=40")));
  show("argon2", await checked("secret", ARGON2));
  show("argon2 of another", await checked("Secret", ARGON2));
  show("no hash", await checked("a", "plain"));
  show("no base64", await checked("a", ARGON2.replace("AAECA", "AA-CA")));
  show(
    "bcrypt of the first libraries",
    await checked("correctbatteryhorsestapler", BCRYPT.replace("$2b", "$2a")),
  );
  show("argon2 too large", await checked("secret", ARGON2.replace("m=64", "m=999999999")));
  // What is no hash of now has to be made again, whatever it is.
  const wrong = [
    "plain",
    "",
    BCRYPT.replace("$2b", "$2x"),
    made.replace(/.$/, "-"),
    made.slice(0, -1),
    `${made}A`,
  ];
  show("made again", wrong.map((phc) => password.needsRehash(phc)).join(" "));
  return lines.join("\n");
}
