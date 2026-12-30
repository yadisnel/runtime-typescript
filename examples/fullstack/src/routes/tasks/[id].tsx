import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { Field, Form, type JSX, Title } from "rt:ui";

import { texts } from "../../messages.ts";
import { read, remove, type Task, update } from "../../server/tasks.server.ts";

export async function loader(ctx: Ctx<{ id: string }>): Promise<Task> {
  return await read.call(ctx, ctx.params.id);
}

export default function EditTask({ data, ctx }: { data: Task; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  const title = texts.t("tasks.edit", {}, language);
  return (
    <>
      <Title>{title}</Title>
      <h1>{title}</h1>
      <Form action={update}>
        <input type="hidden" name="id" value={data.id} />
        <Field
          name="title"
          label={texts.t("tasks.title", {}, language)}
          value={data.title}
          required
        />
        <label>
          <input type="checkbox" name="done" value="true" checked={data.done} />
          {texts.t("tasks.done", {}, language)}
        </label>
        <button type="submit">{texts.t("tasks.save", {}, language)}</button>
      </Form>
      <Form action={remove}>
        <input type="hidden" name="id" value={data.id} />
        <button type="submit">{texts.t("tasks.remove", {}, language)}</button>
      </Form>
    </>
  );
}
