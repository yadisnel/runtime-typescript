// What the ceremonies of the passkeys are asked for, and what the browser takes.

import type { Bytes } from "../bytes/bytes.ts";

export type Requirement = "required" | "preferred";

/** Who a passkey is made for. */
export interface PasskeyUser {
  /** Up to 64 bytes that say nothing of the person: the authenticator shows them to who has it. */
  id: Bytes;
  name: string;
  displayName: string;
}

/** What `registrationOptions` asks of the authenticator. */
export interface RegistrationOptions {
  /** `required` by default, so that the person may sign in without giving a name. */
  residentKey?: Requirement;
  /** `required` by default. */
  userVerification?: Requirement;
}

/** What `authenticationOptions` asks of the browser. */
export interface AuthenticationOptions {
  /** The passkeys of who signs in. Without them the person chooses one of the site. */
  allowCredentials?: Bytes[];
  /** Whether the browser offers the passkeys in a field of the page, without a dialog. */
  conditional?: boolean;
  /** `required` by default. */
  userVerification?: Requirement;
}

interface CredentialDescriptorJSON {
  type: "public-key";
  id: string;
}

/** What `PublicKeyCredential.parseCreationOptionsFromJSON` of the browser takes. */
export interface PublicKeyCredentialCreationOptionsJSON {
  rp: { id: string; name: string };
  user: { id: string; name: string; displayName: string };
  challenge: string;
  pubKeyCredParams: { type: "public-key"; alg: number }[];
  timeout: number;
  authenticatorSelection: {
    residentKey: Requirement;
    requireResidentKey: boolean;
    userVerification: Requirement;
  };
  attestation: "none";
}

/** What `PublicKeyCredential.parseRequestOptionsFromJSON` of the browser takes. */
export interface PublicKeyCredentialRequestOptionsJSON {
  challenge: string;
  timeout: number;
  rpId: string;
  allowCredentials: CredentialDescriptorJSON[];
  userVerification: Requirement;
  /** For `navigator.credentials.get`, which has it outside of the options of the key. */
  mediation?: "conditional";
}
