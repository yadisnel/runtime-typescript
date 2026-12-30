import type { Ctx, Metadata } from "rt:http";
import { locale } from "rt:i18n";
import type { JSX } from "rt:ui";

import { texts } from "../messages.ts";
import "../styles/site.css";

const SOURCE = "https://github.com/yadisnel/runtime-typescript";

export function generateMetadata(ctx: Ctx): Promise<Metadata> {
  const language = locale(ctx);
  const title = texts.t("site.title", {}, language);
  return Promise.resolve({
    title: { default: title, template: `%s | ${title}` },
    description: texts.t("site.lead", {}, language),
  });
}

function Links({ path, language }: { path: string; language: string }): JSX.Element {
  const links = [
    ["/search", texts.t("site.packages", {}, language)],
    ["/advisories", texts.t("site.advisories", {}, language)],
    ["/account", texts.t("site.account", {}, language)],
  ] as const;
  return (
    <>
      {links.map(([href, text]) => (
        <a href={href} aria-current={path === href ? "page" : undefined}>{text}</a>
      ))}
    </>
  );
}

export default function Layout({ children, ctx }: {
  children: JSX.Element;
  ctx: Ctx;
}): JSX.Element {
  const language = locale(ctx);
  const path = ctx.url.pathname;
  return (
    <html lang={language}>
      <body>
        <a class="skip" href="#content">{texts.t("site.skip", {}, language)}</a>
        <header class="top">
          <div class="frame">
            <a class="brand" href="/">{texts.t("site.title", {}, language)}</a>
            <nav class="links"><Links path={path} language={language} /></nav>
            <details class="menu">
              <summary>{texts.t("site.menu", {}, language)}</summary>
              <nav><Links path={path} language={language} /></nav>
            </details>
          </div>
        </header>
        <main id="content" class="frame">{children}</main>
        <footer class="frame"><a href={SOURCE}>{texts.t("site.source", {}, language)}</a></footer>
      </body>
    </html>
  );
}
