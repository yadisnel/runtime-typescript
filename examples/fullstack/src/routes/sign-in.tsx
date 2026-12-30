import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { Field, Form, type JSX, Title } from "rt:ui";

import { texts } from "../messages.ts";
import { signIn } from "../server/account.server.ts";

export default function SignIn({ ctx }: { ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("nav.signIn", {}, language);
  return (
    <>
      <Title>{title}</Title>
      <h1>{title}</h1>
      <Form action={signIn}>
        <Field name="email" type="email" label={texts.t("account.email", {}, language)} required />
        <Field
          name="password"
          type="password"
          label={texts.t("account.password", {}, language)}
          required
        />
        <button type="submit">{title}</button>
      </Form>
    </>
  );
}
