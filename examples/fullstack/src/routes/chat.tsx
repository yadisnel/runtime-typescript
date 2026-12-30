import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { Field, Form, type JSX, Title } from "rt:ui";

import { texts } from "../messages.ts";
import { type Message, recent, say } from "../server/chat.server.ts";

export async function loader(ctx: Ctx): Promise<Message[]> {
  return await recent.call(ctx, null);
}

export default function Chat({ data, ctx }: { data: Message[]; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("nav.chat", {}, language);
  return (
    <>
      <Title>{title}</Title>
      <h1>{title}</h1>
      <ol>{data.map((message) => (<li><strong>{message.author}</strong> {message.body}</li>))}</ol>
      <Form action={say}>
        <Field name="body" label={texts.t("chat.body", {}, language)} required />
        <button type="submit">{texts.t("chat.send", {}, language)}</button>
      </Form>
    </>
  );
}
