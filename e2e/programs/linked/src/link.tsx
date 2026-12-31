import { mail } from "rt:mail";
import type { JSX } from "rt:ui";

/** The email with the link. */
export function Link({ url }: { url: string }): JSX.Element {
  return <mail.Email><mail.Button href={url}>Sign in</mail.Button></mail.Email>;
}
