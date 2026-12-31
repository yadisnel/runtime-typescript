create table accounts (
  id uuid primary key,
  name text not null,
  email text unique check (email = lower(email)),
  github_id bigint unique,
  is_admin boolean not null default false,
  created_at timestamptz not null default now(),
  check (email is not null or github_id is not null)
);

create table passkeys (
  -- In base64url, as the browser says it.
  id text primary key,
  account uuid not null references accounts (id) on delete cascade,
  label text not null,
  -- In PEM.
  public_key text not null,
  algorithm text not null,
  sign_count bigint not null,
  is_backup_eligible boolean not null,
  created_at timestamptz not null default now(),
  used_at timestamptz
);

create index passkeys_account on passkeys (account);

-- What the registry has asked a browser to sign. Each challenge has one answer, of the session that asked for it.
create table ceremonies (
  challenge text primary key,
  account uuid not null references accounts (id) on delete cascade,
  session text not null,
  kind text not null check (kind in ('add', 'show')),
  is_used boolean not null default false,
  expires_at timestamptz not null
);

create index ceremonies_session on ceremonies (session);

create table authenticators (
  account uuid primary key references accounts (id) on delete cascade,
  -- Sealed with the secret of the registry.
  secret text not null,
  -- The hashes of the codes used in the last two minutes: a code is good once.
  used text[] not null default '{}',
  used_at timestamptz not null default now(),
  -- The wrong codes since the last right one. After five of them nobody tries again for 15 minutes.
  failures integer not null default 0,
  blocked_until timestamptz,
  is_confirmed boolean not null default false,
  created_at timestamptz not null default now()
);

create table scopes (
  name text primary key check (name ~ '^[a-z][a-z0-9-]*$'),
  -- What the name looks like, so that no other scope can be taken for it.
  skeleton text not null unique,
  created_by uuid not null references accounts (id),
  created_at timestamptz not null default now()
);

create table members (
  scope text not null references scopes (name),
  account uuid not null references accounts (id) on delete cascade,
  role text not null check (role in ('owner', 'publisher')),
  created_at timestamptz not null default now(),
  primary key (scope, account)
);

create index members_account on members (account);

create table packages (
  id bigint generated always as identity primary key,
  scope text not null references scopes (name),
  name text not null check (name ~ '^[a-z][a-z0-9-]*$'),
  -- What the highest version that is not yanked says; null when all of them are.
  latest text,
  description text not null default '',
  license text not null default '',
  repository text not null default '',
  keywords text[] not null default '{}',
  readme text not null default '',
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  -- The name with its hyphens as spaces and the keywords. The program writes it: a generated column takes only immutable
  -- functions, and `array_to_string` is not one.
  words text not null default '',
  search tsvector not null generated always as (
    setweight(to_tsvector('simple', words), 'A') || setweight(to_tsvector('english', description), 'B')
  ) stored,
  unique (scope, name)
);

create index packages_search on packages using gin (search);
create index packages_updated on packages (updated_at desc) where latest is not null;

create table versions (
  id bigint generated always as identity primary key,
  package bigint not null references packages (id),
  version text not null,
  -- The version without what follows `+`, which makes no other version.
  identity text not null,
  checksum text not null check (checksum ~ '^sha256:[0-9a-f]{64}$'),
  size bigint not null,
  rt text not null,
  dependencies jsonb not null,
  description text not null,
  license text not null,
  repository text not null,
  keywords text[] not null,
  readme text not null,
  published_at timestamptz not null check (published_at = date_trunc('second', published_at)),
  published_by uuid references accounts (id) on delete set null,
  -- The run of the workflow that published it; null for a person.
  run text,
  provenance text not null check (provenance in ('verified', 'unverified')),
  signer text not null,
  signature text not null,
  yanked boolean not null default false,
  unique (package, identity)
);

create function versions_stay() returns trigger language plpgsql as $$
begin
  if tg_op = 'DELETE' then
    raise exception 'a published version is not deleted' using errcode = 'integrity_constraint_violation';
  end if;
  -- An account that leaves takes its name away, and nothing else.
  if to_jsonb(new) - 'yanked' - 'published_by' <> to_jsonb(old) - 'yanked' - 'published_by'
    or (new.published_by is distinct from old.published_by and new.published_by is not null) then
    raise exception 'a published version does not change' using errcode = 'integrity_constraint_violation';
  end if;
  return new;
end
$$;

create trigger versions_stay before update or delete on versions for each row execute function versions_stay();

create table attestations (
  id bigint generated always as identity primary key,
  version bigint not null references versions (id),
  envelope text not null,
  created_at timestamptz not null default now()
);

create index attestations_version on attestations (version);

create table builds (
  id bigint generated always as identity primary key,
  version bigint not null references versions (id),
  target text not null check (target in ('linux-x64', 'linux-arm64')),
  toolchain text not null,
  state text not null default 'queued' check (state in ('queued', 'running', 'passed', 'failed')),
  attempts integer not null default 0,
  claimed_at timestamptz,
  finished_at timestamptz,
  -- What the tests did: 'none' for a package without them.
  tests text check (tests in ('passed', 'failed', 'none')),
  log text not null default '',
  ir_key text,
  ir_checksum text,
  ir_size bigint,
  -- The field `rt-signature` of its answer.
  ir_seal text,
  unique (version, target, toolchain),
  check ((ir_key is null) = (ir_checksum is null)),
  check ((ir_key is null) = (ir_seal is null))
);

create index builds_waiting on builds (id) where state in ('queued', 'running');

create table documents (
  version bigint primary key references versions (id),
  json_key text not null,
  index_key text not null,
  full_key text not null,
  created_at timestamptz not null default now()
);

create table publishers (
  package bigint primary key references packages (id),
  repository text not null,
  workflow text not null,
  -- The number that GitHub gives to the owner of the repository, noted with the first use.
  owner_id text,
  declared_by uuid references accounts (id) on delete set null
);

create table tokens (
  -- The SHA-256 of the token in hexadecimal: nobody reads a token here.
  hash text primary key,
  id uuid not null unique,
  account uuid references accounts (id) on delete cascade,
  scope text references scopes (name),
  package bigint references packages (id),
  actions text[] not null check (actions <@ array['publish', 'yank'] and cardinality(actions) > 0),
  label text not null,
  -- What the identity token of a workflow said, as JSON.
  identity text,
  created_at timestamptz not null default now(),
  expires_at timestamptz not null,
  used_at timestamptz,
  check (expires_at <= created_at + interval '90 days'),
  -- A token is of a person in a scope, or of a workflow for a package.
  check ((account is not null and scope is not null and package is null and identity is null)
    or (account is null and scope is null and package is not null and identity is not null))
);

create index tokens_account on tokens (account);
create index tokens_expiry on tokens (expires_at);

create table device_codes (
  hash text primary key,
  user_code text not null unique,
  state text not null default 'waiting' check (state in ('waiting', 'granted', 'denied')),
  account uuid references accounts (id) on delete cascade,
  scope text references scopes (name),
  actions text[],
  days integer check (days between 1 and 90),
  pause integer not null,
  asked_at timestamptz,
  expires_at timestamptz not null,
  check (state <> 'granted' or (account is not null and scope is not null and actions is not null and days is not null))
);

create index device_codes_expiry on device_codes (expires_at);

create table advisories (
  id text primary key check (id ~ '^RTSA-[0-9]{4}-[0-9]{4,}$'),
  -- None when the problem is of rt itself.
  package bigint references packages (id),
  affected text not null,
  fixed text,
  severity text not null check (severity in ('low', 'medium', 'high', 'critical')),
  description text not null,
  is_withdrawn boolean not null default false,
  written_by uuid references accounts (id) on delete set null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index advisories_updated on advisories (updated_at);

create table signing_keys (
  id text primary key check (id ~ '^ed25519:[0-9a-f]{32}$'),
  public_key text not null unique,
  valid_from timestamptz not null check (valid_from = date_trunc('second', valid_from)),
  valid_until timestamptz check (valid_until = date_trunc('second', valid_until))
);

create function signing_keys_stay() returns trigger language plpgsql as $$
begin
  raise exception 'a signing key is not deleted: what it signed would be worth nothing'
    using errcode = 'integrity_constraint_violation';
end
$$;

create trigger signing_keys_stay before delete on signing_keys for each row execute function signing_keys_stay();
