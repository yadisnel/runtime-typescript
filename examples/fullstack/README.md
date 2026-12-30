# fullstack

Accounts, a list of tasks for each person and a chat for all of them, with the database in a file. Its forms work in a
browser without JavaScript. Start it and sign up in <http://localhost:3000>:

```sh
rt dev
```

| Variable | What it is |
| --- | --- |
| `DATABASE` | the file of the database, `fullstack.db` without it |
| `RT_SECRET` | what seals the cookies, the same in every replica; without it, everybody signs in again after a restart |
| `SMTP_HOST`, `SMTP_PORT` | the mail server of the welcome message, `localhost` and `1025` without them |

The sessions and the passwords are in `src/server/people.ts`, and `src/middleware.ts` finds out who sends each request.
The pages call the functions of the `*.server.ts` files, which ask for the person first.

Two islands run in the browser. `src/conversation.tsx` adds the messages of the chat as they come: each one goes to the
readers of every core, and a reader that lost the connection asks for those after the last one that it has.
`src/task-list.tsx` has a box for each task that says whether it is done. Without JavaScript, the chat has the messages
that there were when the page opened, and you change a task in its own page.

You can read the texts in English and in Spanish in `src/messages.ts`. The tests use the pages as a
visitor does, with a database in memory.
