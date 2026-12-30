// Where a version was built (061 FR-010): the statement of in-toto with the predicate of SLSA, and what the identity token of
// a workflow of GitHub says.
import { digestOf } from "./seal.ts";

/** What the registry reads of the identity token of a workflow. The other claims stay out. */
export interface WorkflowIdentity {
  /** `org/repo`. */
  readonly repository: string;
  readonly repository_owner_id: string;
  readonly repository_id: string;
  /** The commit. */
  readonly sha: string;
  readonly ref: string;
  /** `org/repo/.github/workflows/release.yml@refs/tags/v1`. */
  readonly workflow_ref: string;
  readonly run_id: string;
  readonly run_attempt: string;
  readonly event_name: string;
  readonly runner_environment: string;
}

/** The workflow that may publish a package. */
export interface Publisher {
  readonly repository: string;
  readonly workflow: string;
  /** The number of the owner of the repository, null until the first use. */
  readonly ownerId: string | null;
}

export interface Subject {
  readonly name: string;
  readonly version: string;
  readonly checksum: string;
}

const STATEMENT = "https://in-toto.io/Statement/v1";
const SLSA = "https://slsa.dev/provenance/v1";
const GITHUB = "https://github.com";
const BUILD_TYPE = "https://actions.github.io/buildtypes/workflow/v1";
const LOCAL_TYPE = "https://registry.rt.invalid/buildtypes/local/v1";
/** The builder of a version that a person published. */
export const LOCAL_BUILDER = "local";
const WORKFLOWS = "/.github/workflows/";

/** The name of the file of the workflow of an identity; null for a text that is not one. */
export function workflowFile({ repository, workflow_ref }: WorkflowIdentity): string | null {
  const start = `${repository}${WORKFLOWS}`;
  const [path = ""] = workflow_ref.split("@", 1);
  const file = path.slice(start.length);
  return path.toLowerCase().startsWith(start.toLowerCase()) && file !== "" && !file.includes("/")
    ? file
    : null;
}

/** Why an identity is not that of the publisher of a package; null when it is. */
export function refusal(identity: WorkflowIdentity, publisher: Publisher): string | null {
  const { repository, workflow, ownerId } = publisher;
  if (identity.repository.toLowerCase() !== repository.toLowerCase()) {
    return `the package is published from \`${repository}\`, not from \`${identity.repository}\``;
  }
  if (ownerId !== null && ownerId !== identity.repository_owner_id) {
    return `\`${repository}\` has another owner than when it began to publish the package`;
  }
  // The name of a file does count its capital letters.
  if (workflowFile(identity) !== workflow) {
    return `the package is published by the workflow \`${workflow}\``;
  }
  // The code of a pull request is not that of the repository.
  return identity.event_name.startsWith("pull_request")
    ? "a workflow that a pull request starts does not publish"
    : null;
}

/** The name of the run of a workflow, which is the same for its steps and another one for each attempt. */
export function runOf({ repository_id, run_id, run_attempt }: WorkflowIdentity): string {
  return `${repository_id}/${run_id}/${run_attempt}`;
}

function subjectOf({ name, version, checksum }: Subject): object {
  return { name: `pkg:rt/${name}@${version}`, digest: { sha256: digestOf(checksum) } };
}

/** The statement of a version that a workflow published. */
export function workflowStatement(
  subject: Subject,
  identity: WorkflowIdentity,
  published: string,
): string {
  const { repository, ref, sha, workflow_ref, run_id, run_attempt, event_name } = identity;
  const source = `${GITHUB}/${repository}`;
  return JSON.stringify({
    _type: STATEMENT,
    subject: [subjectOf(subject)],
    predicateType: SLSA,
    predicate: {
      buildDefinition: {
        buildType: BUILD_TYPE,
        externalParameters: {
          workflow: { ref, repository: source, path: workflow_ref.split("@", 1)[0] ?? "" },
        },
        internalParameters: {
          github: {
            event_name,
            repository_id: identity.repository_id,
            repository_owner_id: identity.repository_owner_id,
            runner_environment: identity.runner_environment,
          },
        },
        resolvedDependencies: [{ uri: `git+${source}@${ref}`, digest: { gitCommit: sha } }],
      },
      runDetails: {
        builder: { id: `${GITHUB}/${workflow_ref}` },
        metadata: {
          invocationId: `${source}/actions/runs/${run_id}/attempts/${run_attempt}`,
          finishedOn: published,
        },
      },
    },
  });
}

/** The statement of a version that a person published from their machine, which nobody has checked. */
export function localStatement(subject: Subject, published: string): string {
  return JSON.stringify({
    _type: STATEMENT,
    subject: [subjectOf(subject)],
    predicateType: SLSA,
    predicate: {
      buildDefinition: {
        buildType: LOCAL_TYPE,
        externalParameters: { verified: false },
        resolvedDependencies: [],
      },
      runDetails: { builder: { id: LOCAL_BUILDER }, metadata: { finishedOn: published } },
    },
  });
}

/** What the registry reads of a statement that a workflow made. */
export interface GivenStatement {
  readonly _type: string;
  readonly subject: { readonly digest: { readonly sha256: string } }[];
  readonly predicateType: string;
  readonly predicate: {
    readonly buildDefinition: {
      readonly resolvedDependencies: {
        readonly uri: string;
        readonly digest: { readonly gitCommit?: string };
      }[];
    };
    readonly runDetails: { readonly builder: { readonly id: string } };
  };
}

/** What is wrong with the statement that a workflow gives of an archive; null when it is right. */
export function statementProblem(
  statement: GivenStatement,
  checksum: string,
  identity: WorkflowIdentity,
): string | null {
  if (statement._type !== STATEMENT || statement.predicateType !== SLSA) {
    return `the statement is of in-toto v1 with the predicate ${SLSA}`;
  }
  const [subject] = statement.subject;
  if (statement.subject.length !== 1 || subject?.digest.sha256 !== digestOf(checksum)) {
    return "the subject of the statement is not the archive of the version";
  }
  const { buildDefinition, runDetails } = statement.predicate;
  if (runDetails.builder.id !== `${GITHUB}/${identity.workflow_ref}`) {
    return "the builder of the statement is not the workflow that sends it";
  }
  const source = `git+${GITHUB}/${identity.repository}@`.toLowerCase();
  const isSource = buildDefinition.resolvedDependencies.some(({ uri, digest }) =>
    uri.toLowerCase().startsWith(source) && digest.gitCommit === identity.sha);
  return isSource
    ? null
    : "the statement does not have the repository and the commit of the workflow";
}
