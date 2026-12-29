# Voice app

The Tauri shell opens the screens package and exposes only the commands listed in its capability.

`dev.voice.desktop` is a placeholder until signing. The app keeps no data under this
identifier, so changing it later costs nothing.

## Making a copy for a Mac

From the repo root, run `bash scripts/build-mac-app.sh`. Add `--universal` for a copy that runs
on both chips; this needs both Mac Rust targets (`rustup target add aarch64-apple-darwin
x86_64-apple-darwin`). It writes `dist/voice-<version>-mac-<label>.zip` and its `.sha256`.

The build also downloads the Radio release Voice carries (`builder/install/radio-release.txt` pins
its tag and checksums) with `curl`, so it needs the network, and ships it as `Voice.app/Contents/MacOS/radio`
with Radio's licence and notices in `Contents/Resources/radio`. A download that doesn't match the pin stops the build.
`CONTRIBUTING.md` says how to check a newer Radio before moving the pin.

Voice's own licence, and the licence notices of the open source code Voice is built from, go in
`Contents/Resources` (`LICENSE` and `THIRD-PARTY-NOTICES`). `scripts/third_party_notices.py` writes
the notices at each build from the crates that the app and the `voice` command use and the screens'
installed packages; a licence file it can't read stops the build.

The copy is ad-hoc signed, not by Apple, until the public release (PB-D3), so share it only with
people you know. The build runs only from a git checkout and refuses uncommitted changes under
`builder/`, `crew/`, `scripts/` and the Cargo files. They follow `How to install.txt` inside the zip. Send the `.sha256` line in a separate message that says to check it before running anything
from the zip (the how-to travels in the zip, so it can't vouch for itself); the recipient compares
the zip's SHA-256 as step 3 of `How to install.txt` says.
