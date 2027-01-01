// What a person would do with a button for each step, one after another.
import { passkey } from "rt:auth";
import { island, type JSX, onMount, signal, useAction } from "rt:ui";

import { invite, question, register, signIn, tell } from "./people.server.ts";

function Steps({ person }: { person: string }): JSX.Element {
  const [step, setStep] = signal("waiting");
  const [askToRegister] = useAction(invite);
  const [sendPasskey] = useAction(register);
  const [askToSignIn] = useAction(question);
  const [sendAnswer] = useAction(signIn);
  const [say] = useAction(tell);
  const client = passkey.client();

  const steps = async (): Promise<void> => {
    const made = await client.register(await askToRegister(person));
    await say(`registered: ${await sendPasskey(made)}`);
    await say(`the same answer again: ${await sendPasskey(made)}`);
    const other = await client.register(await askToRegister(`${person} at work`));
    await say(`a second passkey of the person: ${await sendPasskey(other)}`);

    const early = await askToSignIn(null);
    const late = await askToSignIn(null);
    const name = (error: unknown): string => error instanceof Error ? error.name : "no error";
    const first = client.authenticate(early).then(() => "it went on", name);
    const answer = await client.authenticate(late);
    await say(`signed in: ${await sendAnswer(answer)}`);
    await say(`the one before: ${await first}`);
    await askToSignIn(null);
    await say(`an answer to another question: ${await sendAnswer(answer)}`);
  };

  const all = async (): Promise<void> => {
    try {
      await steps();
    } catch (error) {
      await say(String(error));
    }
    await say("end");
    setStep("done");
  };

  onMount(() => {
    all().catch((error: unknown) => setStep(String(error)));
  });
  return <p>{step()}</p>;
}

export const Ceremonies = island(Steps);
