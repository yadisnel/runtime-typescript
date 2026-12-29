// Temporary files and folders, which the end of their block or of the process removes (031 FR-006).

import {
  done,
  fsCall,
  TEMPORARY_END,
  TEMPORARY_FILE,
  TEMPORARY_FOLDER,
  textFrom,
} from "./calls.ts";

/** A temporary file or folder. Removing one that the program already removed or moved does nothing. */
class Temporary {
  readonly path: string;

  constructor(path: string) {
    this.path = path;
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await done(fsCall(TEMPORARY_END).text(this.path));
  }
}

export interface TempDir extends AsyncDisposable {
  readonly path: string;
}

export interface TempFile extends AsyncDisposable {
  readonly path: string;
}

export async function tempDir(prefix = ""): Promise<TempDir> {
  return new Temporary(await textFrom(fsCall(TEMPORARY_FOLDER).text(prefix)));
}

export async function tempFile(prefix = "", suffix = ""): Promise<TempFile> {
  return new Temporary(await textFrom(fsCall(TEMPORARY_FILE).text(prefix).text(suffix)));
}
