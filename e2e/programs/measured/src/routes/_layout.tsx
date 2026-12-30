import type { JSX } from "rt:ui";

export default function Layout({ children }: { children: JSX.Element }): JSX.Element {
  return <html lang="en"><head><title>measured</title></head><body>{children}</body></html>;
}
