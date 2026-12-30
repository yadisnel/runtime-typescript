// Where the sessions and the magic links wait in a server that the processes of a program share.
import type { LinkStore } from "./link_store.ts";
import type { SessionStore } from "./session.ts";

/** Records with a name and a time after which they are not there. */
export interface RecordStore extends SessionStore, LinkStore {}

/** A client of `rt:redis`, or a database of `rt:sql`. */
export interface RecordServer {
  /** The records of `use`, apart from those of the other uses. */
  records$(use: string): RecordStore;
}
