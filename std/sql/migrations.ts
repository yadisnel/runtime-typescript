// Which migrations to run (036 FR-006): the files of the folder against the rows of `rt_migrations`. Nothing here reads a
// file or asks the database.

import { sha256 } from "../crypto/hash.ts";
import { SqlError } from "./errors.ts";

/** A migration of the folder, with the text that undoes it when it has one. */
export interface Migration {
  readonly version: string;
  readonly name: string;
  readonly up: string;
  readonly down: string | undefined;
  readonly checksum: string;
}

/** A row of `rt_migrations`. */
export interface Applied {
  version: string;
  name: string;
  checksum: string;
}

export interface Step {
  readonly migration: Migration;
  readonly isDown: boolean;
}

const FILE = /^([0-9]{4,})_([A-Za-z0-9_-]+?)(\.down)?\.sql$/;

function refused(message: string): SqlError {
  return new SqlError(message, "ERR_MIGRATION");
}

/** `text` with the ends of line of Unix, so that a checkout in Windows has the same checksum. */
function checksumOf(text: string): string {
  return sha256(text.replaceAll("\r\n", "\n")).toHex();
}

/** The order of two versions, which are numbers of any length. */
function compared(one: string, other: string): number {
  const [left, right] = [BigInt(one), BigInt(other)];
  return left === right ? 0 : left < right ? -1 : 1;
}

/** The migrations of the files of a folder, given as name and text, in their order. */
export function migrationsOf(files: readonly [string, string][]): Migration[] {
  const downs = new Map<string, string>();
  const ups: { version: string; name: string; text: string }[] = [];
  for (const [file, text] of files) {
    const found = FILE.exec(file);
    const [version, name] = [found?.[1], found?.[2]];
    if (version === undefined || name === undefined) {
      if (file.endsWith(".sql")) {
        throw refused(`${file} is not the name of a migration, such as 0001_users.sql`);
      }
      continue;
    }
    if (found?.[3] === undefined) {
      ups.push({ version, name, text });
    } else {
      downs.set(`${version}_${name}`, text);
    }
  }
  const sorted = ups.toSorted((one, other) => compared(one.version, other.version));
  for (const [at, one] of sorted.entries()) {
    const next = sorted[at + 1];
    if (next !== undefined && compared(one.version, next.version) === 0) {
      throw refused(`the migrations ${one.name} and ${next.name} have the same number`);
    }
  }
  const migrations = sorted.map(({ version, name, text }) => {
    const down = downs.get(`${version}_${name}`);
    downs.delete(`${version}_${name}`);
    return { version, name, up: text, down, checksum: checksumOf(text) };
  });
  const [alone] = downs.keys();
  if (alone !== undefined) {
    throw refused(`${alone}.down.sql undoes a migration that there is not`);
  }
  return migrations;
}

/** Checks that what was applied is what the folder has. */
function checkApplied(migrations: readonly Migration[], applied: readonly Applied[]): void {
  for (const row of applied) {
    const file = migrations.find((one) => compared(one.version, row.version) === 0);
    if (file === undefined) {
      throw refused(
        `the migration ${row.version}_${row.name} was applied and its file is not there`,
      );
    }
    if (file.checksum !== row.checksum) {
      const message = `the migration ${row.version}_${row.name} changed after it was applied`;
      throw new SqlError(message, "ERR_MIGRATION_CHANGED");
    }
  }
}

/** What takes the database to `target`, or to the last migration: first what is undone, from the last one. */
export function stepsTo(
  migrations: readonly Migration[],
  applied: readonly Applied[],
  target: string | undefined,
): Step[] {
  checkApplied(migrations, applied);
  if (target !== undefined && !/^[0-9]+$/.test(target)) {
    throw refused(`${JSON.stringify(target)} is not the number of a migration`);
  }
  // 0 undoes all of them.
  const isKnown =
    target === undefined ||
    BigInt(target) === 0n ||
    migrations.some((one) => compared(one.version, target) === 0);
  if (!isKnown) {
    throw refused(`there is no migration ${target}`);
  }
  const isWanted = (one: Migration): boolean =>
    target === undefined || compared(one.version, target) <= 0;
  const isApplied = (one: Migration): boolean =>
    applied.some((row) => compared(row.version, one.version) === 0);
  const undone = migrations.filter((one) => isApplied(one) && !isWanted(one)).toReversed();
  const last = undone.find((one) => one.down === undefined);
  if (last !== undefined) {
    throw refused(`the migration ${last.version}_${last.name} has no file to undo it`);
  }
  const done = migrations.filter((one) => !isApplied(one) && isWanted(one));
  return [
    ...undone.map((migration) => ({ migration, isDown: true })),
    ...done.map((migration) => ({ migration, isDown: false })),
  ];
}
