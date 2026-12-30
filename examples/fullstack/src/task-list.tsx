// The tasks of a person, each one with a box that says whether it is done.
import { For, island, type JSX, onMount, Show, signal, useAction } from "rt:ui";

import { mark, type Task } from "./server/tasks.server.ts";

interface TaskListProps {
  tasks: Task[];
  /** The name of the box, in the language of the page. */
  label: string;
}

function Row({ task, label }: { task: Task; label: string }): JSX.Element {
  const [isDone, setDone] = signal(task.done);
  const [isReady, setReady] = signal(false);
  const [send, { pending }] = useAction(mark);
  const turn = async (): Promise<void> => {
    const next = !isDone();
    setDone(next);
    try {
      await send({ id: task.id, done: next });
    } catch {
      setDone(!next);
    }
  };
  onMount(() => setReady(true));
  return (
    <li class={isDone() ? "done" : undefined} aria-busy={pending()}>
      <Show when={isReady()}>
        <input
          type="checkbox"
          aria-label={`${label}: ${task.title}`}
          checked={isDone()}
          onChange={turn}
        />
      </Show>
      <a href={`/tasks/${task.id}`}>{task.title}</a>
    </li>
  );
}

function Rows({ tasks, label }: TaskListProps): JSX.Element {
  return (
    <ul>
      <For each={tasks} key={(task) => task.id}>{(task) => <Row task={task} label={label} />}</For>
    </ul>
  );
}

/** Without JavaScript there are no boxes, and the page of each task has the form that changes it. */
export const TaskList = island(Rows, { name: "tasks" });
