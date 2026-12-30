# Releasing

Push to `main`. [The workflow](../../.github/workflows/release.yml) does the rest in about half an hour, faster when little has changed:

1. Checks types, lint, tests and npm advisories.
2. Builds version `0.1.<run number>` on GitHub's Windows runner.
3. Installs it there, starts it and removes it.
4. In a second job that runs no build code, signs the installer and publishes the release.
5. On a clean machine, installs the previous version, presses its update button, and runs the app tests on the result.

Step 5 comes after publishing, because an update has to be public to be found. If it fails, see "Taking a release back".

Installed copies look for a new version 20 seconds after starting and every 6 hours, then show **Update to …**. Nothing is installed until that's pressed.

Changes to `docs` or Markdown files alone don't make a release. The first line of each commit becomes the release notes, so write it for the people who read them.

## Before a push that matters

- [ ] `npm run check` and `npm run test:app` pass
- [ ] `cargo audit` is clean
- [ ] A database change is a new entry in `migrations.rs`, never an edit of an old one
- [ ] [Known limitations](KNOWN-LIMITATIONS.md) is still true

## Taking a release back

Delete it on GitHub, so that new downloads get the previous one. Copies that already updated don't go back, so push a fix as well.

## The signing key

Updates are signed with a key that only the `release` environment on GitHub and its owner's PC have. The public half is built into every copy.

- **Keep a copy offline.** If the key is lost, installed copies can never update again, and everyone has to download by hand.
- If it leaks, replace it, push a version signed with the old key that carries the new public key, and then switch.

## Code signing

Not done. Windows warns about unknown publishers until there's a certificate, for example through Azure Artifact Signing. It costs money and needs an identity check, so it's the owner's decision. It's separate from the update key above.
