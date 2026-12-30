// The messages of the chat: the ones that the page has, and those that come while somebody reads it.
import { For, island, type JSX, useStream } from "rt:ui";

import { type Message, messages } from "./server/chat.server.ts";

function List({ first }: { first: Message[] }): JSX.Element {
  const after = first.at(-1)?.id ?? 0;
  const coming = useStream(messages, () => ({ after }));
  return (
    <ol aria-live="polite">
      <For each={[...first, ...coming()]} key={(message) => message.id}>
        {(message) => (<li><strong>{message.author}</strong> {message.body}</li>)}
      </For>
    </ol>
  );
}

/** Without JavaScript it is the list of the page, which has the new messages when somebody opens it again. */
export const Conversation = island(List, { name: "conversation" });
