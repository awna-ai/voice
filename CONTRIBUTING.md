# Contributing

Thanks for helping. This kit handles people's private history, so a few rules come first.

- **No real people.** Never add a member folder, a persona, or a real name, handle, email, Slack id,
  workspace or quote, not even in a test. Tests use fictional people (Sam, Robin, Ada, Ari, Alex, Jo)
  and `example.com` domains.
- **No raw history, no audio.** Nothing from `~/.claude/` and no voice recording ever enters the repo.
  `.gitignore` blocks audio files and `crew/*/private.json`; don't weaken it.
- **Test first.** A change to behaviour starts with a failing test in `tests/`.
- **Run the checks** before you open a pull request:

  ```bash
  bash scripts/ci-local.sh
  ```

  It needs Python 3.9 or newer and `shellcheck`. The Rust checks also need Rust 1.99, which
  rustup (https://rustup.rs) installs from `rust-toolchain.toml`; without Rust they are skipped on a
  Mac. Off a Mac the gate exits 75
  before running anything when it would run the Rust tests or suites that skip checks off a Mac
  or Rust is missing, because the agent tests need the Mac's sandbox.
- **Keep the miners private by default.** Anything a miner writes goes to a state or work folder
  outside the repo, with files 0600 and folders 0700.

Open a pull request with what changed, why, and how you tested it.

## Testers' builds

The public build signs in with an Anthropic Console account only. A tester's copy also offers
Claude subscription sign-in. Build it with `bash scripts/build-mac-app.sh --testers`, or
`cargo build -p voice-cli --features claude-subscription` for the command alone. Never hand a
testers' build to anyone outside the testing group. No release passes this feature.

## Moving to a newer Radio

Voice ships Radio's own release, pinned in `builder/install/radio-release.txt`. A release's `SHA256SUMS` comes from the
same place as its files, so a match with it says only that the download is whole. Before you move the pin:

1. Pick a release GitHub marks immutable, so its files can't change after you check them:
   `gh release view <tag> -R awna-ai/radio --json isImmutable`.
2. Download both Mac tarballs and `SHA256SUMS`, and run `shasum -a 256 -c SHA256SUMS`.
3. Read what changed since the pinned tag. The next step runs that code as you, and a match there shows only that the
   release was built from this source, not that the source is safe.
4. Rebuild the tag and compare, as *To check a release against the source* in Radio's README says, on a Mac with the
   versions on the release's *Built with* line. If the archives differ, unpack them and compare `radio`, `LICENSE` and
   `THIRD-PARTY-NOTICES` with `cmp`. If one of them differs, don't move the pin. With other versions a different `radio`
   proves nothing either way, so find a Mac that has them.
5. Put the tag and the two checksums from step 2 in `builder/install/radio-release.txt`, and the same tag on every
   `radio-client` and `radio-panels` line in `builder/*/Cargo.toml`, with `Cargo.lock`. `radio-ui`, in
   `builder/ui/package.json`, is pinned to a commit of its own and moves separately.
6. In the pull request, say what you rebuilt and whether it matched.

## Releasing

Before tagging a release, run `bash scripts/release-check.sh <commit>`; it must say the commit
passed. `main` is checked after lands by `bash scripts/verify-main.sh`, which runs the full gate
on the newest `main` and moves `refs/green/main` when it passes. If `main` goes red twice,
releases stay frozen until a fix passes.

Use semver tags `vX.Y.Z`, on the commit the build comes from. Bump the workspace version in
`Cargo.toml`, `builder/app/tauri.conf.json` and `builder/ui/package.json` together.
