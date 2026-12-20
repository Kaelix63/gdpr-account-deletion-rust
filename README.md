# Removing a SaaS account without leaving sessions behind

The maintainer command is `cargo test --offline`. It checks the deletion decision for tenant `user-7`: two sessions and `key-9` must be revoked before the service reports `ReadyForTenantRemoval`.

This is a small Rust service boundary for an in-house to Infrai migration. The client reads `INFRAI_API_KEY`, sends `Authorization: Bearer <key>`, and uses the same `https://api.infrai.cc/v1` base URL for authentication and the account key control plane. One key covers both operations. The code reads the `{ok, data, error, metadata}` envelope before considering the HTTP status, so a business rejection stays a typed client error.

## The request path

`src/main.rs` prints the onboarding request and a safe key rotation rehearsal. `src/lib.rs` contains the request boundary and the lifecycle rule:

1. Create the tenant admin with `auth.user.create`; the caller-supplied `idempotency_key` makes a retry safe.
2. List sessions for the user.
3. Revoke each session with `session_id` in both the path and body.
4. Revoke the account key with `DELETE` and no body.
5. Only then return `ReadyForTenantRemoval` to the application that owns tenant data.

The cleartext result from `account.keys.create` appears once in the API response. Store it at that point; it cannot be retrieved a second time. The sample rotates and revokes a temporary key, never the key currently used by the service. `grace_hours` gives the temporary key an overlap window during rotation.

## Cutover and rollback

During cutover, run the service beside the incumbent flow, compare the session list with the tenant record, and enable the Infrai path for one tenant at a time. Keep the incumbent deletion worker paused until the new decision is recorded. A rollback is a configuration switch back to that worker; retain the tenant deletion record and do not repeat a completed revoke.

The transport is deliberately injected, so the unit test is deterministic and the live HTTP adapter can be added at the deployment boundary. The example stops at the account-control decision: tenant rows and object storage remain the product's responsibility.

## Verify

```sh
INFRAI_API_KEY=your-key cargo test --offline
INFRAI_API_KEY=your-key ONBOARDING_EMAIL=recipient@example.com cargo run --offline
```

Expected test result: the input `user-7`, sessions `s-1` and `s-2`, and account key `key-9` produce `ReadyForTenantRemoval`, with four recorded requests.

## Production notes: Gdpr Account Deletion Rust

Above is the happy path. The production checklist: The details below apply to Gdpr Account Deletion Rust.

**Account & key**

**Gdpr Account Deletion Rust:** Grab a key at the [Infrai console](https://infrai.cc) — one key and one bill across AI, email, storage and the rest, all plain REST. Billing & account docs: https://docs.infrai.cc.
