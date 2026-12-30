import type { Ctx, Metadata } from "rt:http";
import type { JSX } from "rt:ui";

export const metadata: Metadata = {
  title: { default: "Shop", template: "%s | Shop" },
  description: "All",
};

export default function Layout({ children, ctx }: {
  children: JSX.Element;
  ctx: Ctx;
}): JSX.Element {
  return (<html lang="en"><body><nav>{ctx.url.pathname}</nav>{children}</body></html>);
}
