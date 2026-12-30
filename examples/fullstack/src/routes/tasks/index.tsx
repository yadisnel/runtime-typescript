import type { Ctx } from "rt:http";
import { locale } from "rt:i18n";
import { Field, Form, type JSX, Title } from "rt:ui";

import { texts } from "../../messages.ts";
import { create, list, type Task } from "../../server/tasks.server.ts";
import { TaskList } from "../../task-list.tsx";

export async function loader(ctx: Ctx): Promise<Task[]> {
  return await list.call(ctx, null);
}

export default function Tasks({ data, ctx }: { data: Task[]; ctx: Ctx }): JSX.Element {
  const language = locale(ctx);
  return (
    <>
      <Title>{texts.t("nav.tasks", {}, language)}</Title>
      <h1>{texts.t("nav.tasks", {}, language)}</h1>
      <p>{texts.t("tasks.count", { count: data.length }, language)}</p>
      <TaskList tasks={data} label={texts.t("tasks.done", {}, language)} />
      <Form action={create}>
        <Field name="title" label={texts.t("tasks.title", {}, language)} required />
        <button type="submit">{texts.t("tasks.add", {}, language)}</button>
      </Form>
    </>
  );
}
