// The buttons that make a passkey and use one, which need JavaScript: only the browser has the passkeys.
import { passkey } from "rt:auth";
import { island, type JSX, onMount, Show, signal, useAction } from "rt:ui";

import type { Gated } from "../server/accounts.ts";
import {
  addPasskey,
  askForPasskey,
  askNewPasskey,
  showPasskey,
} from "../server/passkeys.server.ts";

interface ButtonProps {
  /** The page that opens at the end. */
  page: Gated;
  text: string;
  /** What to say when the browser ends without a passkey. */
  failed: string;
}

interface AddProps extends ButtonProps {
  /** The name of a passkey that gets no other. */
  name: string;
  /** The label of the field with the name, or null for none. */
  label: string | null;
}

/** The code of the errors that the registry explains to the person. */
const EXPLAINED = "ERR_REGISTRY";

function whyOf(error: unknown, failed: string): string {
  return error instanceof Error && error.code === EXPLAINED ? error.message : failed;
}

function textOf(event: Event): string {
  const field: unknown = event.target;
  const hasText = typeof field === "object" && field !== null && "value" in field;
  return hasText && typeof field.value === "string" ? field.value : "";
}

function Button({ text, failed, isMain, press }: {
  text: string;
  failed: string;
  isMain: boolean;
  press: () => Promise<void>;
}): JSX.Element {
  const [isReady, setReady] = signal(false);
  const [isBusy, setBusy] = signal(false);
  const [why, setWhy] = signal("");
  const run = async (): Promise<void> => {
    setBusy(true);
    setWhy("");
    try {
      await press();
    } catch (error) {
      setWhy(whyOf(error, failed));
    } finally {
      setBusy(false);
    }
  };
  onMount(() => setReady(true));
  return (
    <>
      <button
        type="button"
        class={isMain ? "main" : undefined}
        disabled={!isReady() || isBusy()}
        aria-busy={isBusy()}
        onClick={run}
      >
        {text}
      </button>
      <Show when={why() !== ""}><p role="alert" class="danger">{why()}</p></Show>
    </>
  );
}

function Add({ page, text, failed, name, label }: AddProps): JSX.Element {
  const [written, setWritten] = signal("");
  const [ask] = useAction(askNewPasskey);
  const [send] = useAction(addPasskey);
  const client = passkey.client();
  const press = async (): Promise<void> => {
    const answer = await client.register(await ask(null));
    const own = written().trim();
    await send({ answer, label: own === "" ? name : own, page });
    setWritten("");
  };
  return (
    <div class="fields">
      {
        label === null
          ? null
          : (
              <>
                <label for="passkey-name">{label}</label>
                <input
                  id="passkey-name"
                  maxLength={60}
                  autoComplete="off"
                  value={written()}
                  onInput={(event) => setWritten(textOf(event))}
                />
              </>
            )
      }
      <Button text={text} failed={failed} isMain={label === null} press={press} />
    </div>
  );
}

function Use({ page, text, failed }: ButtonProps): JSX.Element {
  const [ask] = useAction(askForPasskey);
  const [send] = useAction(showPasskey);
  const client = passkey.client();
  const press = async (): Promise<void> => {
    await send({ answer: await client.authenticate(await ask(null)), page });
  };
  return (<div class="fields"><Button text={text} failed={failed} isMain press={press} /></div>);
}

/** Makes a passkey and adds it to the account. */
export const AddPasskey = island(Add, { name: "add-passkey" });

/** Shows a passkey of the account as its second factor. */
export const UsePasskey = island(Use, { name: "use-passkey" });
