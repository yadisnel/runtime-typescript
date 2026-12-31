import type { JSX } from "rt:ui";

import "../styles/site.css";

export default function Layout({ children }: { children: JSX.Element }): JSX.Element {
  return <html lang="en"><head><title>hydrated</title></head><body>{children}</body></html>;
}
