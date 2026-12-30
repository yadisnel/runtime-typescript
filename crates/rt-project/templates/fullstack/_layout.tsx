import type { Metadata } from "rt:http";
import type { JSX } from "rt:ui";

import logo from "../../assets/logo.svg";
import "../../assets/global.css";

const NAME = "{{name}}";

export const metadata: Metadata = {
  title: { default: NAME, template: `%s | ${NAME}` },
  description: "What there is and how many",
};

export default function Layout({ children }: { children: JSX.Element }): JSX.Element {
  return (
    <html lang="en">
      <body>
        <header><a href="/"><img src={logo.url} width={24} height={24} alt="" />{NAME}</a></header>
        <main>{children}</main>
      </body>
    </html>
  );
}
