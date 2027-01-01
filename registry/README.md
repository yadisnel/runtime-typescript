# The package registry

This is the registry that `rt publish`, `rt add` and `rt audit` talk to. It is an rt application, which you can run for the
packages of your own organization.

## What it needs

- PostgreSQL. The registry applies the files of `migrations/` when it starts, before it listens. It looks for that folder in
  the one where it is started, so copy it beside the executable and start the registry there.
- A bucket of S3 or of a service with its API. Without one, the objects are in a folder of the machine, which is only good
  for one replica.
- A Docker Engine for each architecture that it builds, with the image of `builder/`. At least one is needed to publish.
- An OAuth application of GitHub, for people to sign in. Its callback is `<address>/account/github/callback`.
- A server of mail, for people to sign in with a link and to know that a second factor of their account has changed. Without
  one, they sign in only with GitHub and get no notice.

## Settings

| Variable | What it is |
|----------|------------|
| `DATABASE_URL` | The address of the database. Secret |
| `APP_ADDRESS` | Where people and `rt` find the registry, without a path. The tokens of GitHub Actions are asked for this address. The registry does not start without it, nor with one that is not of HTTPS outside of `localhost` |
| `APP_SIGNING_KEY` | The key that signs the versions. Secret |
| `APP_SECRET` | At least 32 characters that seal the sessions and the second factors. Secret |
| `RT_SECRET` | What seals the link that a browser asks for and the errors of the forms. Every replica needs the same one; a single replica may go without it. Secret |
| `APP_STORAGE_BUCKET`, `APP_STORAGE_REGION`, `APP_STORAGE_ENDPOINT` | The bucket. The endpoint is only for services that are not AWS |
| `APP_STORAGE_ACCESS_KEY_ID`, `APP_STORAGE_SECRET_ACCESS_KEY` | The credentials of the bucket, when the machine does not have its own. Secret |
| `APP_STORAGE_FOLDER` | The folder of the objects when there is no bucket |
| `APP_GITHUB_CLIENT_ID`, `APP_GITHUB_CLIENT_SECRET` | The OAuth application. The second one is secret |
| `APP_MAIL_HOST`, `APP_MAIL_SECURE` | The server of mail. With `starttls` in `APP_MAIL_SECURE` it is called at port 587; with `tls`, at 465 |
| `APP_MAIL_USER`, `APP_MAIL_PASSWORD` | Its login. The second one is secret |
| `APP_MAIL_FROM` | The address that the links and the notices about second factors come from |
| `APP_BUILDER_IMAGE` | The image of `builder/`, with its digest |
| `APP_BUILDER_NETWORK` | The Docker network of the containers |
| `APP_BUILDER_REGISTRY` | The address of the registry in that network |
| `APP_BUILDER_TOOLCHAIN` | The version of `rt` in the image, as `rt version` says it. The IR is kept by this version, and nothing is built when the image has another one. The registry does not start without it |
| `APP_BUILDER_X64_URL`, `APP_BUILDER_ARM64_URL` | The API of each engine. An empty one is not built |
| `APP_BUILDER_X64_CA`, `APP_BUILDER_X64_CERT`, `APP_BUILDER_X64_KEY` | The TLS certificates for that engine, in PEM. The same three exist for `ARM64`. The key is secret |
| `APP_BUILDER_SLOTS` | How many containers run at once in each engine |

If `APP_SECRET` changes, everybody has to sign in again and the codes of the authenticator apps can no longer be checked.

Passkeys belong to the host of `APP_ADDRESS`. If it changes, nobody can use the ones that they have.

## The signing key

`APP_SIGNING_KEY` is the base64 of 64 bytes: the 32 secret ones of an Ed25519 key and then its 32 public ones. This makes
one and gives it to the command that keeps it, without showing it or leaving it in a file. Put the command of your secret
store in place of `store-secret`:

```sh
key=$(openssl genpkey -algorithm ed25519 -outform DER | openssl base64 -A)
{
  printf %s "$key" | openssl base64 -d -A | tail -c 32
  printf %s "$key" | openssl base64 -d -A | openssl pkey -inform DER -pubout -outform DER | tail -c 32
} | openssl base64 -A | store-secret
unset key
```

To change the key, start the registry with another one. The first replica that starts puts it in the table
`signing_keys` and gives an end to the key before, which is an hour later so that the other replicas can go on signing
until they start with the new one too. Do it within that hour, because a replica whose key has ended answers 503 to
`rt publish`. The old public key stays in `/.well-known/rt-registry-keys`, and what it signed is still verified.

If somebody else got the key, end it at once. The registry publishes nothing until it starts with another one:

```sql
update signing_keys set valid_until = now() where id = '<id of the key>';
```

## The builder

`builder/Dockerfile` says how to build its image. The registry opens each package only in a container of this image, with
no capabilities, a user without rights, 4 GiB of memory, two processors and 512 processes.

The code of a package runs in these containers. Put the engines in machines that do nothing else and that hold no
credentials, because whoever got out of a container would be in that machine. The network has to be internal, with the
registry as the only thing that a container can reach:

```sh
docker network create --internal rt-registry
```

The API of an engine gives full control of its machine, so use TLS with client certificates and let only the registry
reach its port.

## Administrators

Ask the person to sign in once, which makes their account. Then this lets them write the advisories that `rt audit`
reads, with `POST /api/v1/advisories` and `PUT /api/v1/advisories/{id}`, always in a session where they have shown
their second factor in the last 12 hours:

```sql
update accounts set is_admin = true where email = '<address>';
```

Somebody who loses the app and the passkeys of their second factor cannot make tokens or scopes. Check who they are
before you take them away:

```sql
delete from authenticators where account = (select id from accounts where email = '<address>');
delete from passkeys where account = (select id from accounts where email = '<address>');
```

## Tests

`rt test` needs Docker for PostgreSQL. It needs Chromium too, which opens the pages in `tests/browser.test.ts`. The
tests put a fake engine in place of the containers of the builder. With Docker you can also try the whole registry and
its real builder: `registry/tests/local/run.sh` takes your `rt` and the folder of a toolchain for Linux.

`scripts/test-registry.sh` does both from a checkout, on Linux or macOS: it builds the toolchain first.
