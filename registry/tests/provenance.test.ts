import { expect, test } from "rt:test";
import { validate } from "rt:validate";

import {
  type GivenStatement,
  localStatement,
  type Publisher,
  refusal,
  runOf,
  statementProblem,
  type WorkflowIdentity,
  workflowFile,
  workflowStatement,
} from "../src/lib/provenance.ts";

const IDENTITY: WorkflowIdentity = {
  repository: "acme/dates",
  repository_owner_id: "17",
  repository_id: "99",
  sha: "0123456789abcdef0123456789abcdef01234567",
  ref: "refs/tags/v1.0.0",
  workflow_ref: "acme/dates/.github/workflows/release.yml@refs/tags/v1.0.0",
  run_id: "1000",
  run_attempt: "2",
  event_name: "push",
  runner_environment: "github-hosted",
};
const PUBLISHER: Publisher = { repository: "acme/dates", workflow: "release.yml", ownerId: null };
const CHECKSUM = `sha256:${"a".repeat(64)}`;
const SUBJECT = { name: "@acme/dates", version: "1.0.0", checksum: CHECKSUM };
const DAY = "2026-12-29T10:00:00Z";

function statement(): GivenStatement {
  return validate<GivenStatement>(JSON.parse(workflowStatement(SUBJECT, IDENTITY, DAY)));
}

test("the workflow of the package publishes it", () => {
  expect(refusal(IDENTITY, PUBLISHER)).toBeNull();
  expect(refusal(IDENTITY, { ...PUBLISHER, ownerId: "17" })).toBeNull();
  const renamed = { ...IDENTITY, workflow_ref: "Acme/Dates/.github/workflows/release.yml@main" };
  expect(refusal({ ...renamed, repository: "Acme/Dates" }, PUBLISHER)).toBeNull();
  expect(runOf(IDENTITY)).toBe("99/1000/2");
});

test("another workflow does not", () => {
  const wrong: [Partial<WorkflowIdentity>, string][] = [
    [{ repository: "eve/dates" }, "not from `eve/dates`"],
    [{ workflow_ref: "acme/dates/.github/workflows/test.yml@main" }, "`release.yml`"],
    [{ workflow_ref: "acme/dates/.github/workflows/Release.yml@main" }, "`release.yml`"],
    [{ workflow_ref: "acme/tools/.github/workflows/release.yml@main" }, "`release.yml`"],
    [{ event_name: "pull_request_target" }, "pull request"],
  ];
  for (const [change, why] of wrong) {
    expect(refusal({ ...IDENTITY, ...change }, PUBLISHER) ?? "").toContain(why);
  }
  expect(refusal(IDENTITY, { ...PUBLISHER, ownerId: "18" }) ?? "").toContain("another owner");
});

test("the file of a workflow is directly in its folder", () => {
  const file = (workflow_ref: string): string | null => workflowFile({ ...IDENTITY, workflow_ref });
  expect(file("acme/dates/.github/workflows/a.yml@main")).toBe("a.yml");
  expect(file("acme/dates/.github/workflows/a/b.yml@main")).toBeNull();
  expect(file("acme/dates/release.yml@main")).toBeNull();
  expect(file("")).toBeNull();
});

test("the statement of a workflow has the archive, the commit and the run", () => {
  const text = workflowStatement(SUBJECT, IDENTITY, DAY);
  expect(statementProblem(statement(), CHECKSUM, IDENTITY)).toBeNull();
  for (const part of [
    `"digest":{"sha256":"${"a".repeat(64)}"}`,
    `"digest":{"gitCommit":"${IDENTITY.sha}"}`,
    "https://github.com/acme/dates/actions/runs/1000/attempts/2",
    `"builder":{"id":"https://github.com/${IDENTITY.workflow_ref}"}`,
  ]) {
    expect(text).toContain(part);
  }
});

test("a statement of something else is refused", () => {
  const problem = (given: GivenStatement): string =>
    statementProblem(given, CHECKSUM, IDENTITY) ?? "";
  const right = statement();
  expect(problem({ ...right, predicateType: "https://slsa.dev/provenance/v0.2" })).toContain(
    "slsa.dev",
  );
  expect(problem({ ...right, subject: [] })).toContain("subject");
  expect(problem({ ...right, subject: [{ digest: { sha256: "b".repeat(64) } }] })).toContain(
    "subject",
  );
  const { predicate } = right;
  const builder = { ...predicate, runDetails: { builder: { id: "https://github.com/eve/x" } } };
  expect(problem({ ...right, predicate: builder })).toContain("builder");
  const uri = "git+https://github.com/acme/dates@refs/tags/v1.0.0";
  const buildDefinition = {
    resolvedDependencies: [{ uri, digest: { gitCommit: "f".repeat(40) } }],
  };
  expect(problem({ ...right, predicate: { ...predicate, buildDefinition } })).toContain("commit");
});

test("the statement of a person says that nobody checked it", () => {
  const text = localStatement(SUBJECT, DAY);
  expect(text).toContain("\"builder\":{\"id\":\"local\"}");
  expect(text).toContain("\"verified\":false");
});
