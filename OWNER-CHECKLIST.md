# Owner checklist: publishing on crates.io

The crate `exponentialcms-client` is not on crates.io yet. No crates.io account or token exists on our hosts, and
none was created. Everything else is ready: the Release workflow publishes a tag `v<version>` as soon as a token is
there, and never a version that is on crates.io already. These steps need the owner.

1. **Sign in to crates.io** at <https://crates.io> with the GitHub account that should own the crate (crates.io has
   no accounts of its own; it uses GitHub). Verify the account's email address under Account Settings: crates.io
   publishes only from accounts with a verified address.
2. **Make an API token** (Account Settings, API Tokens, New Token): name `exponentialcms-client-rust release`, scopes
   `publish-new` and `publish-update`, crate pattern `exponentialcms-client`, an expiry of a few days.
3. **Give it to the repository** as the secret `CARGO_REGISTRY_TOKEN`:

   ```sh
   gh secret set CARGO_REGISTRY_TOKEN -R se7enxweb/exponentialcms-client-rust
   ```

4. **Publish the released version**: run the Release workflow for the existing tag (it skips the GitHub release,
   which exists, and publishes the crate):

   ```sh
   gh workflow run release.yml -R se7enxweb/exponentialcms-client-rust -f tag=v0.0.1
   ```

   Then check <https://crates.io/crates/exponentialcms-client> and, a few minutes later,
   <https://docs.rs/exponentialcms-client>.
5. **Switch to trusted publishing** (no stored token at all): on crates.io, the crate's Settings, Trusted
   Publishing, add GitHub with owner `se7enxweb`, repository `exponentialcms-client-rust`, workflow `release.yml`
   and no environment. Then delete the secret and revoke the token:

   ```sh
   gh secret delete CARGO_REGISTRY_TOKEN -R se7enxweb/exponentialcms-client-rust
   ```

   From then on the Release workflow gets a short-lived token from crates.io through GitHub's OIDC for each tag.
6. **Optional: more owners**, so the crate does not depend on one account: `cargo owner --add github:se7enxweb:<team>
   exponentialcms-client` (a team of the se7enxweb organization) or `cargo owner --add <login>`.
