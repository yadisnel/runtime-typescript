import type { Ctx, Metadata } from "rt:http";
import { locale } from "rt:i18n";
import { Form, type JSX } from "rt:ui";

import { texts } from "../messages.ts";
import { signOut } from "../server/account.server.ts";
import { sessions } from "../server/people.ts";
import "../styles/site.css";

export const metadata: Metadata = {
  title: { default: "Tasks and talk", template: "%s | Tasks and talk" },
  manifest: "/manifest.webmanifest",
};

export function generateMetadata(ctx: Ctx): Promise<Metadata> {
  return Promise.resolve({ description: texts.t("home.lead", {}, locale(ctx)) });
}

export default async function Layout({ children, ctx }: {
  children: JSX.Element;
  ctx: Ctx;
}): Promise<JSX.Element> {
  const language = locale(ctx);
  const isSignedIn = await sessions.read(ctx) !== null;
  return (
    <html lang={language}>
      <body>
        <header>
          <a href="/">{texts.t("title", {}, language)}</a>
          <nav>
            {
              !isSignedIn
                ? (
                    <>
                      <a href="/sign-in">{texts.t("nav.signIn", {}, language)}</a>
                      <a href="/sign-up">{texts.t("nav.signUp", {}, language)}</a>
                    </>
                  )
                : (
                    <>
                      <a href="/tasks">{texts.t("nav.tasks", {}, language)}</a>
                      <a href="/chat">{texts.t("nav.chat", {}, language)}</a>
                      <Form action={signOut}>
                        <button type="submit">{texts.t("nav.signOut", {}, language)}</button>
                      </Form>
                    </>
                  )
            }
          </nav>
        </header>
        <main>{children}</main>
      </body>
    </html>
  );
}
