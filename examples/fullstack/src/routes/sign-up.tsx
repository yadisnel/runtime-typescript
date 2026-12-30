import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { Field, Form, type JSX, Title } from "rt:ui";

import { texts } from "../messages.ts";
import { signUp } from "../server/account.server.ts";

export default function SignUp({ ctx }: { ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("nav.signUp", {}, language);
  return (
    <>
      <Title>{title}</Title>
      <h1>{title}</h1>
      <Form action={signUp}>
        <Field name="name" label={texts.t("account.name", {}, language)} required />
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
