# Owner checklist: crates.io

State (2026-12-16): the crate [exponentialcms-client](https://crates.io/crates/exponentialcms-client) is on
crates.io; 0.0.1 was published by the Release workflow with the owner's API token, once. Since then the crate uses
**trusted publishing**: crates.io trusts the workflow `release.yml` of `se7enxweb/exponentialcms-client-rust` (no
environment), and each tag `v<version>` gets a short-lived token through GitHub's OIDC. No token is stored in the
repository.

What stays with the owner:

1. **The API token "Exponential"** (root-only on the servers) is not needed by this repository any more. Keep it for
   other crates, or revoke it on crates.io (Account Settings, API Tokens) when it is not.
2. **More owners**, so the crate does not depend on one account: `cargo owner --add github:se7enxweb:<team>
   exponentialcms-client` (a team of the se7enxweb organization) or `cargo owner --add <login>`.
3. **If the workflow file is renamed**, change the trusted publisher on crates.io (the crate's Settings, Trusted
   Publishing) in the same step, or the next release cannot publish.
4. **docs.rs** builds each version by itself: <https://docs.rs/exponentialcms-client>.
