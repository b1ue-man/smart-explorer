# Releasing & the update flow (end-to-end)

How a new version goes from a commit to an installed app updating itself.
One version number drives everything: `native/Cargo.toml`.

```
 finish task batch + development validation
   ─▶ top-level wrapper bumps Cargo.toml once
   ─▶ one complete release build
       ├─▶ update feed   version + source-bound manifest + Windows/Linux app/updater/se + hashes
       │                 + signed Android APK + hash
       └─▶ installer     Windows NSIS + Linux install-linux.sh
   ─▶ commit + push main
   ─▶ release trigger ─▶ static exact-byte CI validation/publication
                     ─▶ GitHub Release vX.Y.Z  (verified feed payloads/hashes + installer/script/dll/share servers)
                                         │
 installed app on launch ──▶ reads update_source (default: the Git feed on main)
                          ──▶ newer version? ──▶ stage + SHA-check app/updater/se
                                                ──▶ ask user ──▶ helper transaction + restart
 Android app ──▶ same feed: version.txt ──▶ download APK + SHA-256 check ──▶ system installer
```

The version is consistent across all outputs because each reads it from
`Cargo.toml` (the APK's `versionName`/`versionCode` included). Never hand-edit `version.txt` — the top-level release script
writes it last.

The bulk-access mount source and exact revised private-Dokany dependency were
approved by the [single remote task suite](https://github.com/b1ue-man/smart-explorer/actions/runs/34218461978)
on 2026-09-08, then published by the existing terminal remote wrapper as
[v0.5.154](https://github.com/b1ue-man/smart-explorer/releases/tag/v0.5.154).
The [publication record](MOUNT_BULK_ACCESS.md#accepted-exact-candidate-2026-09-08)
binds the approving source, retained dependency and release commit. Approval
alone is not publication; use the versioned feed and matching GitHub Release
for current release truth.

## ⚠️ Prerequisite for auto-update to work: the repo must be PUBLIC

The default update source (since the release after v0.5.190) is the **GitHub
release feed**:

```
https://github.com/b1ue-man/smart-explorer/releases/latest/download
```

The updater (desktop and Android) reads `version.txt` there and then takes every
payload and `.sha256` from `releases/download/v<version>/`, so a release published
in between cannot mix versions. A repository link, its `main` branch and the
former raw feed of `main` (`raw.githubusercontent.com/…/main/release-native/update-feed`,
written into `update_source.txt` by installs up to 0.5.190) normalize to it.
Installs up to 0.5.190 still read the raw feed of `main`; the committed
`release-native/update-feed/` stays in `main` until every install runs a version
with the release feed (plan `docs/plaene/2026-11-01-idealzustand/plan.md`, D8).

Release assets of a **private** repo require auth, so an anonymous app gets `404`
and can't self-update. Make the
repository **public** (Settings → General → Danger Zone → Change visibility) and
the feed + Release downloads work for everyone. Until then, only a signed-in
user can pull updates.

## Pinned Dokany installer dependency

The optional Windows remote-drive feature uses the official [Dokany
2.3.1.1000 runtime](https://github.com/dokan-dev/dokany/releases/tag/v2.3.1.1000),
with DLL API 231 and kernel-driver protocol 0x190 (decimal 400).
The recommended NSIS installer embeds exactly one official dependency:
`Dokan_x64.msi` is an optional, standard-selected offline component. The Smart
Explorer application remains a per-user install; only this machine-wide MSI
step asks for UAC. Silent NSIS installs must explicitly pass
`/S /INSTALLDOKANY=1`; plain `/S` skips Dokany and never introduces an
unexpected elevation. Smart Explorer's uninstaller removes its installed
notices but never uninstalls or downgrades the shared Dokany runtime.

`native/dokany-runtime.nsh` is the single manifest consumed by Rust, NSIS and
both dependency fetchers. Its reviewed pin is:

- version `2.3.1.1000`, DLL API `231`, driver protocol `0x190`/`400`, file
  `Dokan_x64.msi`;
- `https://github.com/dokan-dev/dokany/releases/download/v2.3.1.1000/Dokan_x64.msi`;
- exactly `9,269,248` bytes; and
- SHA-256 `69ff8cb37bfec3a75921c85ffd1c6370b50a9ec4ecef2cf3a009d488dcbf5465`.

`native/fetch-dokany-runtime.ps1` and `.sh` fetch that exact pin into ignored
build state and reject a size or hash mismatch. The complete release wrapper
resolves it before the build, passes it to NSIS, then uses 7-Zip to extract the
embedded MSI from the completed installer and compares its size and SHA-256
again. This MSI remains inside the Windows installer: it is not a standalone
update-feed payload or GitHub Release asset, and portable/auto-updated users get
it on demand: the drive host installs it at the first mount behind UAC and mounts
again (install-on-use, `mount/os/windows/runtime_install.rs`), and the GUI button
and `se drive install-runtime` do the same ahead of time. The official
`dokan2.dll`, `dokan2.sys`, `DokanSetup.exe`, debug installers and unreviewed
Dokany files must not be copied beside Smart Explorer or added as separate
assets. The candidate's separate reviewed private-DLL embedding is described
below; it never changes the shared System32 installation.

The GUI/CLI downloader allows HTTPS only, at most two redirects, and only the
exact source URL or GitHub's `release-assets.githubusercontent.com` host as the
final URL. It caps the response at the pinned size plus one byte, then verifies
exact size and SHA-256. On Windows it opens a direct regular, non-reparse MSI
without write/delete sharing, hashes that locked handle, and verifies its
Authenticode chain with `WinVerifyTrust` including revocation checks. It also
opens every normalized parent below the stable volume/share root as a direct
non-reparse directory handle without delete sharing. The file and parent-chain
handles stay open while a UAC `runas` launch invokes the `msiexec.exe` resolved
from System32, so the elevated reopen is bound to the verified pathname, with
`/passive /norestart ADDLOCAL=DokanDriverFeature
INSTALLDEVFILES=0`. An exit code 0 is not enough: the postcheck must load only
`%WINDIR%\System32\dokan2.dll`, see DLL API 231 from `DokanVersion()`, and see
driver protocol 0x190/400 from `DokanDriverVersion()`. The GUI/CLI automatic
path installs only for an absent runtime or an unavailable driver. A genuinely
incompatible installed shared runtime fails with the exact observed API or
protocol and is never automatically overwritten or downgraded.

The official project provides signed release drivers, so users need neither
Developer Mode nor `TESTSIGNING`. The application remains delay-loaded and its
non-drive features must work without Dokany. Install the notice plus GPL-3.0,
LGPL-3.0 and MIT texts from `third-party/dokany/` with Smart Explorer. These
packaging, signature and version-domain claims were checked against the
[tagged README](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/README.md)
and [tagged API header](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/dokan.h),
the [tagged driver header](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/sys/public.h),
and the [version-query implementation](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/version.c)
on 2026-07-22. If the supported ABI, driver protocol, or MSI changes, review and update the
manifest, Rust validation, fetchers, installer, license notices and user/native
documentation together.

## Pinned FFmpeg runtime of the Windows viewer (plan 2026-11-17 P8)

The Windows screen viewer decodes with FFmpeg (D3D11VA, DXVA2, software) and loads it at run time;
nothing links against it. `native/ffmpeg-runtime.nsh` is the single manifest read by Rust
(`crates/engine/src/screen/os/windows/ffmpeg_runtime.rs`), NSIS (`native/installer.nsi`) and both
fetchers. Pin (checked 2026-11-17 by downloading and hashing):

- archive `ffmpeg-n8.1.3-27-g8dca1586f4-win64-lgpl-shared-8.1.zip` of BtbN FFmpeg-Builds, release
  `autobuild-2026-10-31-12-59` (a month-end build, kept two years by BtbN's retention policy),
  `https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-10-31-12-59/ffmpeg-n8.1.3-27-g8dca1586f4-win64-lgpl-shared-8.1.zip`,
  exactly `80,356,594` bytes, SHA-256 `5cef7bc48e513f3cee7c881e8b2999d835541edb1846c3e89443a67f8f8556ab`
  (the same digest the GitHub release API reports for the asset);
- shipped from it: `avutil-60.dll` (3,021,824 bytes, `46ad0647…1950`), `swresample-6.dll`
  (747,008 bytes, `790d6feb…ef62`), `avcodec-62.dll` (91,620,864 bytes, `71ad4d3a…70d9`) and
  `LICENSE.txt` (GNU LGPL v3, 7,651 bytes); full hashes in the manifest. The configure line inside
  `avutil-60.dll` has `--enable-version3` and neither `--enable-gpl` nor `--enable-nonfree`.

`native/fetch-ffmpeg-runtime.ps1` and `.sh` fetch the archive into the ignored
`native/target/installer-dependencies/ffmpeg-<release>/`, check size and SHA-256, extract the three
DLLs and the licence and check each against its pin. `native/publish-update.ps1 -Stage Package` runs
the PowerShell fetcher, passes `/DFFMPEG_DIR` to `makensis`, and after the build extracts the three
DLLs from the installer with 7-Zip and compares their SHA-256 with the fetched files. The installer puts
them into `$INSTDIR\ffmpeg\` (`SetOverwrite ifdiff`, so an unchanged pin is not rewritten under a
running viewer) and `NOTICE.txt`, `LICENSE-LGPL-3.0.txt`, `LICENSE-GPL-3.0.txt` into
`$INSTDIR\licenses\FFmpeg\`; the uninstaller removes both folders. The DLLs are no release asset and
no update-feed payload (the 28 assets stay): an installation updated by the auto-updater, or a
portable copy, downloads the same pinned archive once in the background when the background service
or a viewer starts (retried after a failure, state in `se screen codec`; the integration tests set
`SE_CODEC_DOWNLOADS=off`) and keeps the checked files in `<app data>\screen\ffmpeg\<release>\`; until then, or offline, Media
Foundation decodes. `SE_FFMPEG_DIR` loads a user's own interface-compatible build without the pins
(LGPL v3 section 4 d 1, `third-party/ffmpeg/NOTICE.txt`). Moving the pin to another FFmpeg major
version means new layout facts in `crates/engine/src/screen/core/ffmpeg_layout.rs` from that
version's headers (`docs/GOTCHAS.md`, picture chain).

## Pinned virtual display driver of the Windows host (plan 2026-11-17 P5)

The Windows screen host shows its desktop in the viewer's resolution through the MIT-licensed
indirect display driver of [VirtualDrivers/Virtual-Display-Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver).
`native/vdd-driver.nsh` is the single manifest read by Rust
(`crates/engine/src/screen/os/windows/virtual_display_pins.rs`) and NSIS. Pin (checked 2026-11-18
by downloading and hashing; the GitHub release API reports the same archive digest):

- release `25.7.23`, asset `VirtualDisplayDriver-x86.Driver.Only.zip` (despite the name an x64
  package: its INF installs `[Standard.NTamd64]`, `MttVDD.dll` is a PE32+ AMD64 image, DriverVer
  12/24/2024 11.30.4.434, source tag `24.12.24`), exactly `132,118` bytes, SHA-256
  `e24210692b442b39af763536330ce78b423f19342b7a7792c26de3944e418b3a`;
- used from it: `mttvdd.cat` (13,017 bytes), `MttVDD.dll` (251,640 bytes), `MttVDD.inf`
  (4,132 bytes); full hashes in the manifest. The archive's `vdd_settings.xml` is not used: se
  writes its own mode list.

The binary is no release asset, no update-feed payload and not embedded in the installer (the 28
assets stay). The installer section `Virtueller Bildschirm … (UAC erforderlich)` (`SEC_VDD`,
selected in an interactive setup, `/INSTALLVDD=1` in a silent one) runs
`"Smart Explorer Updater.exe" --display-driver install`; after every completed auto-update the
updater starts `--display-driver after-update` in its own process (an offer the user declined once
is not repeated unless se installed the driver before). Both ask for one UAC confirmation only when
`windows_driver::driver_step` has something to do; the elevated process
(`--display-driver-elevated`) decides again by itself, downloads the archive by itself, checks every
pin, keeps the package in `%ProgramData%\SmartExplorer-VirtualDisplay` (owner Administrators;
SYSTEM and Administrators full control, LOCAL SERVICE and Users read), signs `mttvdd.cat` with a
certificate created on the device, trusts it in `LocalMachine\Root` and `TrustedPublisher`, deletes
its private key, writes `vdd_settings.xml` and the registry value `VDDPATH`, creates the root device
`Root\MttVDD` and installs the package. The same driver files are never signed again: a broken
device or a new mode list only reinstalls the signed package. The result line is in
`last-run.txt` of that directory. The uninstaller removes the licence text only; the driver, its
certificate and its directory stay (removal needs the elevation the silent uninstall avoids).
Moving the pin means new hashes in the manifest, a check of the driver's configuration interface
(`VDDPATH`, `vdd_settings.xml`, hardware id) and of its INF architecture section.

## Windows installer and Linux script (0.5.183)

- **Installer sections** (`native/installer.nsi`): `Smart Explorer (erforderlich)` (`SEC_MAIN`);
  `se Desktop (optional)` (`SEC_DESKTOP`, not selected by default, `/DESKTOP=1` selects it in a
  silent setup, runs `se desktop enable --json`, a failure keeps the installation); the Dokany
  section (`SEC_DOKANY`, UAC); the virtual display section (`SEC_VDD`, UAC only when the driver
  changed, `/INSTALLVDD=1` in a silent setup). After the main files, `SEC_MAIN` runs
  `se desktop restart`.
- **License texts installed** under `$INSTDIR\licenses\`: `Dokany\` (NOTICE and the GPL, LGPL
  and MIT texts), `Rust-Crates\THIRD-PARTY-LICENSES.txt` and `OpenH264\BINARY_LICENSE.txt`
  (`native/installer.nsi:136-144`).
- **Build input.** The installer embeds `third-party/rust-crates/THIRD-PARTY-LICENSES.txt`
  (`native/installer.nsi`, `SEC_MAIN`); the desktop programs and the Android library embed it
  too (`native/build.rs`). The `prepare` job of `.github/workflows/release.yml` generates this
  canonical input once with `native/rust-licenses.ps1 -Mode Generate -EnsureTool` (exit 0 means
  complete, exit 2 lists every gap and stops the release); the Windows, Linux and Android jobs
  build from exactly those bytes, Android bound by their SHA-256. `-EnsureTool` installs the
  release's prebuilt cargo-about 0.9.2 on x86_64 Linux and Windows, bound to the SHA-256 GitHub
  lists for the archive, and otherwise builds it with `cargo install`. The pinned generator reads
  the shipped manifests and lockfiles; missing or incomplete license texts stop the build. The
  generated file joins the release commit.
- **Uninstall of the account service** (`native/installer.nsi`, section `Uninstall`): if
  `sc.exe query SmartExplorerExecAccounts` finds the service, an interactive uninstall asks whether
  to delete the `se-remote` account with its profile folder. The answer defaults to No; Yes adds
  `--delete-remote-account`. The uninstaller then runs `se.exe share exec accounts remove`, which
  asks for administrator rights itself (UAC). A silent uninstall raises no UAC prompt and only
  names the command. If the removal fails, the uninstaller names the service and the folder
  `exec-accounts` under `%ProgramFiles%`.
- **Login entries removed** from `HKCU\...\Run`: `SmartExplorerSync`, `SmartExplorerDrives` and
  `SmartExplorerDesktop` (`native/installer.nsi`, `Uninstall` section).
- **Linux script** (`install-linux.sh`): options `--with-fuse`, `--with-desktop`, `--cli-only`,
  `--no-gui-start`, `--dry-run`, `-h`/`--help`. `--with-desktop` cannot be combined
  with `--cli-only` or `--no-gui-start`. A desktop installation normally restarts
  se Desktop; `--no-gui-start` installs the complete verified bundle without
  starting a GUI. CLI-only installation beside an existing app requires that
  app to match the same feed version and expected app SHA-256; otherwise it
  requests a complete installation instead of mixing product generations.

The checked-in build workflow sets explicit job limits for every build and
publication job: 360 minutes for complete release, Windows native validation
and Windows GNU build; 180 minutes for Android; 120 minutes for candidate
inspection, Windows release integration and publication. These limits do not
create additional task-suite invocations.

## Linux FUSE runtime (fuse3)

Linux drives (`se drive mount`, from 0.5.183) use FUSE through the Rust crate `fuser`
(`native/Cargo.toml`, pinned `=0.18.0`). The crate is statically linked; the system
needs the `fuse3` package at run time. `/dev/fuse` must be readable and writable for the
user, and `fusermount3` must be setuid root (`native/crates/engine/src/mount/os/linux_os/fuse_runtime.rs`,
module header). A missing `fuse3` is installed on use: the drive host, and ahead of time
`se drive install-runtime`, run `pkexec se rdp host-setup --system package-install:fuse`
(apt-get, dnf, pacman or zypper, plus `modprobe fuse` without `/dev/fuse`;
`native/crates/engine/src/login/os/linux_os/package_install.rs`). The same step installs
FreeRDP 3 (`package-install:freerdp`) when Remote Desktop finds no client and dnsmasq
(`package-install:dnsmasq`) for the LAN uplink. `install-linux.sh --with-fuse` installs `fuse3` from the distribution's package sources
(apt, dnf, pacman or zypper); without the flag se installs it at the first mount. It then
checks `fusermount3` (setuid root) and `/dev/fuse` and warns when either is not ready
(`install-linux.sh`, function `check_fuse`).

## Exec account service is not part of the update feed

The Exec account service (`se share exec accounts setup`, administrator) is installed
outside the update feed in `release-native/update-feed/`; the updater code has no reference
to its files (`native/crates/engine/src/updater/`). Its program copy keeps the version it was installed with until an administrator runs
`se share exec accounts update` after an update of Smart Explorer:

- Linux: `/usr/local/sbin/smart-explorer-exec` (`native/crates/engine/src/share/os/linux_os/exec_binary_copy.rs`).
- Windows: `%ProgramFiles%\Smart Explorer\exec-accounts\se.exe` (`native/crates/engine/src/share/os/windows/exec_account_config.rs`).

The app reports the service as outdated when its helper protocol number differs from
`HELPER_PROTOCOL` (Linux: `native/crates/engine/src/share/os/linux_os/exec_helper_client.rs`; Windows:
`native/crates/engine/src/share/os/windows/exec_account_client.rs`).

## Private-DLL dependency: approve once, reuse exact bytes

The mount runtime includes a modified user-mode DLL with corrected batching; the
official MSI, System32 DLL, signed driver and API/protocol requirements stay
unchanged. Its pinned source, patch, toolchain/provenance contract and source
delivery are documented in
[the private dependency recipe](../native/dokany-private/README.md).

The single task-suite entrypoint must prepare this dependency on its configured
remote Windows runner through `native/prepare-dokany-private.ps1`, then exercise
those exact bytes together with the complete mount candidate. Preparation is
remote-only and builds no driver. Once the suite approves the dependency, the
release owner retains and commits exactly these inputs, recording the approving
run:

- `native/assets/dokany-private/dokan2.dll`;
- `native/assets/dokany-private/manifest.json`; and
- `native/assets/dokany-private/corresponding-source.zip`.

The current retained set was approved in run `34218461978` at source
`0bfdc0665ba746493304030dc18e89bde11e36d6` (since the history rewrite of 2026-11-01
`b0e82b474d8e5457700292478f96e9d1258af754`, `docs/plaene/2026-11-01-idealzustand/commit-map.txt`). Exact payload/provenance identities and
observed continuation/fallback behavior are recorded in
[MOUNT_BULK_ACCESS.md](MOUNT_BULK_ACCESS.md#accepted-exact-candidate-2026-09-08).
The older `34049677053` approval is historical provenance for the preceding
dependency in [MOUNT_OPTIMIZATION.md](MOUNT_OPTIMIZATION.md#approved-exact-dependency-and-observed-behavior).

The terminal release must not rebuild this DLL, replace it with an independently
prepared copy, or treat a preparation result alone as suite approval. Before
expensive builds, `publish-release-local.ps1` invokes the dependency verifier
with `-VerifyOnly -RequireApproved`. This checks the canonical tracked, unchanged
inputs and their exact payload/source/provenance hashes; absent, partial or
mismatched inputs fail. Its Windows and Linux-host cross-platform feed leaves
repeat that verification; the Windows wrapper's WSL Linux-only leaf neither
builds nor consumes the Windows DLL.
All release paths reject `SMART_EXPLORER_DOKANY_DLL_DIR` and
`SMART_EXPLORER_DOKANY_DLL_SHA256` bootstrap overrides. These variables belong
only to controlled task-suite preparation, not publication.

The approved DLL and corresponding source travel inside the Windows application
and `se` payloads. Runtime staging verifies bytes and preserves source/license
documents for portable and auto-updated users in a separate hash-addressed
runtime directory, outside disposable remote-content eviction. Do not add an
unreviewed new feed or publication asset as a substitute for that delivery.

Only the verified private path enables batching. Rejected or unavailable private
inputs fall back to the official non-batched runtime; an unfinished private
attempt retains a per-mount/payload marker that chooses the official path on
the next Retry. `--system-runtime` and the GUI compatibility choice bypass
private selection. This is not live DLL replacement or a promise of automatic
recovery from every hang. Candidate scope and validation limits are in
[MOUNT_OPTIMIZATION.md](MOUNT_OPTIMIZATION.md).

## Cut a release with the assets-only workflow (2026-11-02)

`.github/workflows/release.yml` publishes a release whose payloads live only in the GitHub
Release; no build is committed to Git (plan `docs/plaene/2026-11-01-idealzustand/plan.md`, D8).

1. Push the finished batch to `main`, then dispatch the workflow with the full `main` SHA:
   `source_sha=<sha>`, `dry_run=false` (a dry run builds and verifies everything into a draft under
   the tag `dryrun-vX.Y.Z-<run id>` and deletes it again; no commit, tag or visible release). Before any build starts, the
   job `plan` requires the repository secret `SE_UPDATE_SIGNING_KEY` (step „Require the release
   signing key“); without it the run stops there, before the first build, commit, tag or upload.
2. Jobs: `plan` (Tagged/Bump/Resume plan of `native/release-version.ps1`, exact source binding),
   `prepare` (version, embedded SSH-agent bundles, license notices), then in parallel three
   `windows-build` runners (`native/publish-update.ps1 -Stage Build -Programs …`: app and MCP
   launcher, `se` and updater, share server and context-menu DLL; the build is CPU-bound on four
   cores) followed by `windows` (`-Stage Package -Prebuilt …`: installer, portable copies and feed
   from those programs, no compiling), two `linux-build` runners (`native/publish-linux-feed-wsl.sh
   --stage gui|static` with `SMART_EXPLORER_BUILD_JOBS`, `SMART_EXPLORER_RELEASE_LTO=thin`,
   `SMART_EXPLORER_SYSTEM_LINKERS=1`: the glibc desktop app, and updater, CLI, MCP launcher and share
   server for musl) followed by `linux` (`--stage package --prebuilt …`: feed and share server), and
   two `android-lib` runners (`android/build-release-apk.sh --abi arm64-v8a|x86_64 --lib-out …` with
   `CARGO_BUILD_JOBS=<cores>` and `SMART_EXPLORER_PREPARED_RUST_LICENSES_SHA256`) followed by
   `android` (`--prebuilt-libs …`: Gradle, signing, verification), all from the files of `prepare`,
   finally `publish`
   (`native/publish-release-assets.ps1`).
3. `publish` assembles the 26 build assets, signs the release manifest (`release-manifest` and
   `release-manifest.sig`, see „Release signature“ below; 28 assets in total), checks every `.sha256` sidecar, the installer's embedded
   payloads and `se.exe --version`, commits only `native/Cargo.toml`, `native/Cargo.lock`,
   `native/agent-bin/*` and `third-party/rust-crates/THIRD-PARTY-LICENSES.txt`, pushes `main`
   fast-forward and the tag, uploads into a draft, compares every uploaded size and SHA-256 digest
   with the expected value, then marks the release latest and waits until
   `releases/latest/download/version.txt` answers the new version.
4. The committed `release-native/update-feed/` stays at v0.5.192: it is the bridge for installs up to
   0.5.190, which still read the raw feed of `main`; every later version reads the release feed.

Dry run 41393646281 (2026-11-02) on 0ea59fb1: 32.8 minutes in total (release v0.5.193 before the
splits: 54). Windows programs 5.2 (share server and DLL), 17.5 (app) and 24.5 minutes (`se` and
updater, on a runner that also compiled the shared dependencies 1.6 times slower) plus 3.1 for
packing, Linux 13.1 (desktop app) and 17.9 (static programs) plus 1.1 for staging, Android 11.3 and
11.5 per ABI plus 6.4 for the APK; publish verified all 26 assets in the draft.

### Release signature (since 2026-11-07)

Every release from the workflow carries two assets beyond the 26 build assets:

- `release-manifest`: UTF-8 text with LF line ends. Line 1 is `smart-explorer-release-manifest 1`,
  line 2 is `version X.Y.Z`, and each following line is `<sha256> <size> <name>` for one build
  asset, in ascending byte order of the names. The manifest names every build asset and no
  other file.
- `release-manifest.sig`: the Ed25519 signature (RFC 8032, pure, no pre-hash) over the exact bytes
  of the manifest, as 128 lowercase hex digits and one LF.

The desktop app, `se update` and the update helper verify the signature against the public key
compiled into the program before they stage anything, then check each payload's size and SHA-256
against the signed values. The check and its consequences are described in the README under
„Signierte Updates“.

The signing key is the repository secret `SE_UPDATE_SIGNING_KEY` (PEM, Ed25519). Only the publish
step of `.github/workflows/release.yml` reads it, in that step's environment; the step checks the
signature against the public key before the release commit, the tag and the upload. A key that
does not match stops the release there. The key is not stored in the repository, in artifacts or in
logs. Replacing the key makes the new releases unverifiable for installed versions that carry the
old public key; those versions refuse the update (fail closed) and must be updated by hand, so a
key change is a deliberate act.

Releases published before this contract have no manifest. An installation of the new code asks
for confirmation for each such update (`unsigned_release`). A plain `http://` feed without a
manifest also needs confirmation for each update (`unsigned_http_feed`). A feed with a manifest
but an invalid or missing signature is never installed, not even after confirmation.

The Android APK update is outside this check: the Android package installer verifies the APK's
signing certificate against the installed app, and the update checks the APK's `.sha256` sidecar.

## Cut a release

Historical note: the wrapper described below (`native\publish-release-local.ps1`) no longer makes
releases (see AGENTS.md). Its counts (26 publication assets) refer to that retired wrapper; the
current release path is `.github/workflows/release.yml`, described above.

### Task suites since 2026-11-07

`.github/workflows/crates-task.yml` (`native/test-crates-task.py`) is the suite of every Rust test.
Part `workspace` runs on Linux and Windows: all crate tests with `cargo test` (one thread per
binary), the programs and their integration tests with cargo-nextest, and then the crate tests that
are `#[ignore]` because they need an environment a plain run lacks, each group with that
environment (`IGNORED_GROUPS` in the script): direct opening and reconnect, and sync paths and
links, with isolated app data and the suite switches (Linux and Windows); the egui layout harness
with its visuals folder (Linux); real ACL, token, junction and read-helper fixtures with the
runner's administrator token and `SeBackupPrivilege` (Windows; assumed for `windows-2025`, the
group fails with the reason when one is missing). The other parts: `windows-gnu` (GNU ld),
`android` (JNI library, Kotlin, JVM tests), `agent` (SSH-agent bundles) and `servers` (Linux:
`share-server` with `tests/relay_startup.rs` and `se-agent`, the two packages outside the
workspace). A change needs no suite of its own for such tests; a suite of its own remains only
where the test needs real servers, containers, a driver, a device or a desktop session.

Since 2026-11-08 (plan `docs/plaene/2026-11-08-offene-punkte/`) `part=suite` also starts two more
parts. `s4` measures the share of encryption in a Share transfer (the ignored tests
`s4_messung_task_*`, decision E30) on `ubuntu-24.04`, `ubuntu-24.04-arm` and `windows-2025`, one
job per platform; it builds with `--profile speed`, because the development profile measures the
QUIC code several times slower, prints exactly one line `S4-MESSUNG` (with `gezaehlt_mib`, the MiB of one
counted Share run: 1024, or less on a runner that cannot move 3 GiB within the 60 s of the case) and fails with the line
`S4-BEFUND` when encryption takes 10 % or more of a transfer. `e2e` (Linux) builds `se` and the
share server and runs `native/test-share-code-renewal-e2e.sh`: the Direct-code renewal across real
processes with an online contact, an offline contact that returns, the published v0.5.195 `se`
without `code_renewal_v1` (downloaded from that GitHub Release, SHA-256 checked) and a removed
contact. Part `workspace` additionally expects every test of that batch by name exactly once
(`BATCH_TESTS`), runs the ignored login-records test as root on Linux with a system account the
suite creates and removes again, and has two more Windows groups (a vault folder behind an NTFS
junction; a vault folder by its 8.3 short name, with 8.3 names switched on for the volume of the
temp folder). Part `servers` expects the share-server tests of that batch by name, and part
`android` reads the JUnit reports and expects every method of `RdpDiagnosticsTaskTest` to pass.

Since 2026-11-14 (plan `docs/plaene/2026-11-14-verbindungen-je-zweck/`, package P8) the suite also
covers the batch "Verbindungen je Zweck". Part `workspace` expects the 67 new Rust tests of its
packages, of the repair of the connection drops and of the two reviews by name exactly once, on the
operating system they run on (`VERBINDUNGEN_TESTS`; two X11 tests on Linux only), and part `android`
expects the four methods of `ScreenCursorEventTest`. Part `verbindungen` measures M1 to M4 and M6 to
M9 of the plan (C7) with the ignored tests `verbindungen_messung_task_*` of the engine, built with
`--profile speed` like `s4` and run alone on their runner, one job per platform on `ubuntu-24.04`,
`ubuntu-24.04-arm` and `windows-2025` (job timeout 150 min). M1 (send bundle 10/20 and 40/80, one and
four connections), M9 (ACK frequency), M4 (TCP tunnel) and M6 (stations of the picture path at 1080p,
1440p and 2160p) run on every platform unshaped. On `ubuntu-24.04` the suite shapes the loopback with
netem (the first command loads `sch_netem`, installing `linux-modules-extra` when needed) for M2
(picture next to a transfer, Cubic against the yielding controller with T of 15, 25 and 50 ms), M3
(list requests during a transfer) and M8 (20 short Exec jobs) on the links `lan` and `wan`, and for
M7 (picture under loss) on `loss` and `loss1`; the links `lan`, `wan` and `loss` come unchanged from
`PROFILES` in `native/rdt_task/speed_net.py`, `loss1` (1 % loss, 40 ms round trip, 100 Mbit/s) from
`native/crates_task_verbindungen.py`. The H.264 cases use Cisco's OpenH264 from the pinned file of
`openh264_pins.rs` (downloaded without redirects, size and SHA-256 checked, handed to the tests as
`SE_SCREEN_TASK_OPENH264`) on Linux x86_64 and Windows; Windows measures them a second time with the
Media Foundation software coder; Linux ARM64 has no pin, its H.264 lines say `nicht_verfuegbar`
(B2 stays `unbekannt` there). Every case prints one line `VERBINDUNGEN-MESSUNG fall=<M> plattform=<os-arch>
variante=<name> profil=<link> <size>=<value> ...`; the job writes them to the step summary and to
`verbindungen-messung.txt` in the uploaded logs. A measurement that did not measure (a test that
failed, a line missing or twice, `status=fehler`, a line of another link or platform) fails the job;
a value beyond a threshold never does by itself. The evaluation prints `VERBINDUNGEN-BEFUND` lines.
The acceptances fail the job when not passed, so that the next run of the same suite confirms the
corrected value (plan D4, N1): E2 on `lan` and `wan` (picture latency p95 with a transfer at most
50 ms above the picture alone, the transfer alone under the yielding controller at least 95 % of
Cubic, and, fixed by P8 after the transport review, the transfer next to a picture at least 25 % of
Cubic's with the picture, so that it is not starved) for the T the build ships (`DEFAULT_TARGET`,
read from the source); E4 (list p95 with priority -1 at most 10 % above priority 0, a P8 assumption
for the noise); E7 (tunnel at least 20 % faster, Linux x86_64). The conditions never fail it: B1 and B4
(M7, with the round trips of the links; the line has no p99, so B1 may say `unbekannt`), B2 (encoding
p95 at 1440p above 16.7 ms, decoding above 8 ms), B3 (setup at least 50 % of the time to the first
byte on `wan`), B5 (ACK frequency at least 10 % faster), the control connection (list p95 above 2 x
round trip + 50 ms), X-TCP (four connections below 2.5 Gbit/s on Linux x86_64) and MAX_EXTRA (four
connections at least 15 % faster than one), each with the numbers it rests on. The job
`verbindungen-gesamt` runs after the three platform jobs, reads their line files and prints what
needs every platform: `DRIVER_RATE` (80 % of the single-connection rate of the slowest platform), the
send bundle, MAX_EXTRA and B5 on at least two platforms; it fails when a platform delivered no lines.
Thresholds the plan names are the plan's (C7, E2, E5 to E7, E10, E11, C5); three are this package's
assumptions (the 25 % and the 10 % above, and that the send bundle 40/80 counts as a gain when it is not
slower than 10/20, which E5 leaves to M1). The measurements M2 and M3 use stand-ins for the picture
stream (60 frames of 16 666 bytes a second) and the list request (9 bytes out, 4096 back), the
Exec measurement M8 leaves out hello, session proof and rights (`docs/TODO.md` VERB-MESSUNG).

Since 2026-11-15 (plan `docs/plaene/2026-11-14-verbindungen-je-zweck/bildkette.md`, source state: implemented, not compiled, not run on hardware, waits for suite and release) part `workspace` also
expects the 229 new Rust tests of the batch (210 `bildkette_task_*`, 19 `verbindungen_task_*`) by
name exactly once, on the operating system they run on (`BILDKETTE_TESTS` in
`native/test-crates-task.py`: `both`, `linux`, `windows`). Two of the ignored tests of that batch run
in the ignored groups of the Linux job: `bildkette_task_linux_hw_av1_roundtrip_psnr` (SVT-AV1 and
dav1d; the step "Linux test packages" of `crates-task.yml` builds SVT-AV1 v3.1.0 from source,
`libSvtAv1Enc.so.3`, because Ubuntu 24.04 ships only 1.7.0, which the engine refuses, and installs
`libdav1d7`, the package of `libdav1d.so.7`) and
`bildkette_task_chain_host_process_crash_ends_only_its_session` (the development `se` that
`compile_stage` builds into `native/target/debug`). Four tests need a graphics card that no hosted
runner has (`#[ignore = "…; Suite keine (kein Runner mit Grafikkarte)"]`, register suite
`keine (kein Runner mit Grafikkarte)`; `docs/TODO.md` VERB-TESTS-OHNE-SUITE).

On 2026-11-07 the evaluation of the suites (TODO TESTS-BEWERTUNG) removed eight suites whose
tests crates-task already ran: `fixes-2026-10-27`, `ideal`, `lan-cleanup`, `media-navigation`,
`mount-recovery-cache`, `share-write-mount-save`, `sync-transparency` and `windows-direct`, with
their scripts and `native/test-ci-automation-task.ps1` (it checked the former release wrapper; the
size and SHA-256 of every asset are checked by `release.yml` at each publication). Eight suites and one
script were merged: `analysis-plugin` into `ai-plugin-task.yml` (stages `ssh-sessions`, `share-sessions`,
priority paragraph and `alwaysLoad` in the catalog check), `android-background` into
`android-task.yml` (`BackgroundReachTaskTest` and `BootPrepTaskTest` run in its device job; the
Share server tests run in crates-task `servers`), `startup-regression` into `sync-reliability-task.yml`
(case C08), and `direct-open`, `gui-design`, `search-recursive-access`, `share-remote`,
`sync-paths` and `native/test-remote-drive-task.sh` into crates-task. The batch gates against the
base commits of earlier batches (rustfmt and clippy on the lines since a base commit, and the
`fetch-depth: 0` checkouts, Windows targets and MinGW installs that only served them) are gone from
the remaining suites `filter-transfer`, `cli-discoverable-update`, `transfer-engine`, `luecken`,
`ai-plugin`, `delete-speed`, `links` and the host job of `android-task`. The rustfmt and clippy checks
left are those of `build.yml` (`cargo fmt --all -- --check`, clippy with `-D warnings`); they run on
pushes and pull requests whose head commit carries neither `[skip ci]` nor `[task candidate]`, and they
fail on the older drift recorded as [TODO.md](TODO.md) H1 until it is cleared. The update stage of
`luecken-task.yml` and its Android upgrade job take the published `se` and APK 0.5.180 from the GitHub
Release v0.5.180 (`gh`, `GH_TOKEN`), as case C08/C09 of `sync-reliability-task.yml` does for v0.5.169. Expected test counts and test lists of
these suites name the tests that exist after the merges of the evaluation: a merged test is a table
test, and its old name remains as a plain function (a table row) without `#[test]`, so counts come
from functions with `#[test]` or `#[tokio::test]`. The paragraphs below that name the removed suites
are history.

Every Rust test that needs services, servers, devices, a network environment, installed programs,
rights or environment variables of one suite carries `#[ignore = "<need>; Suite <name>"]`; a plain
`cargo test` (build.yml, crates-task) does not start it, and the suite named in the attribute starts
it on purpose with `--ignored` or `--include-ignored` and the environment it builds. crates-task has
no list of skipped tests any more. Where the suites start them: `sync-reliability-task` (the five
tests that need the provider manifest or a live Google account, `--include-ignored --exact`);
`review-task` (stage `runtime-behavior` of `native/review-task-native.py`, cases in the manifest
section `native.runtime`: the six `review_task_s09_transport_*` tests with the runner's private
IPv4 interface from `SE_REVIEW_LAN_IP`, `_IFINDEX` and `_IFNAME`, the three `review_task_y156_*`
tests with isolated app data, on Linux the mounts of `native/review-task-runtime.sh`
(`review_task_publishing_never_replaces_on_network_and_fuse_mounts` on an sshfs mount,
`review_task_fat_and_exfat_targets_report_their_limits` on FAT32 and exFAT loop images) and, in a
second run of `review-task-runtime.sh --watch-limit`, `review_task_watch_limit_falls_back_to_polling`
under `fs.inotify.max_user_watches=16`; the stage `native-behavior` starts the OpenH264, GPU,
Media Foundation and candidate-`se` tests with `--include-ignored`);
`mount-optimization-task` (`mount_optimization_task_private_runtime_selection_and_rejections` with
the official Dokany runtime and `SMART_EXPLORER_DOKANY_DLL_SHA256`); `speed-setup-task` and
`fixes-2026-10-28-task` (`removable_media_task_paste_into_root_and_folder` on the attached FAT32 and
exFAT volumes; `speed-setup-task` also starts the crash-log and G3 cases of `--test transfer_task`
against its servers, the `einrichtung_task_` RDP and xrdp cases on its prepared runner and, with
`measure`, the `speed_task_remote_*` benchmarks); `copy-paste-task` (the 37 `copy_paste_task_` tests,
`--include-ignored`); `transfer-engine-task` (the container and throughput tests of
`native/tests/transfer_containers.rs` and `transfer_throughput.rs`, the OLE clipboard round trip on
Windows); `windows-remote-task`, `mount-batching-task` (their real-Dokany drive tests);
`rechte-desktop-tresore-task` (every entry of `native/rdt_task/expected_signals.txt` with the option
`ignored`, and the `--test speed_task` cases of its speed stages); crates-task (the groups of
`IGNORED_GROUPS` and, on Linux, the program test
`real_systemd_cgroup_exec_provider_contains_and_drains_processes` of `se_cli`, which fails instead of
passing when the host has no systemd manager). Exception: the twelve benchmarks
`speed_task_local_{small,medium,large}_{gui,cli,move_same_volume,move_cross_volume}` of
`native/crates/transfer/src/transfer/os/shared/engine/speed_task_local_tests.rs` name
`rechte-desktop-tresore-task`, but no suite starts them yet (`docs/TODO.md` TESTS-BEWERTUNG). `desktop_task_gnome_extension_static` needs `node`,
fails visibly without it and stays without `#[ignore]` because the rechte-desktop-tresore suite
lists it as an ordinary test.

For the historical 0.5.150 Dokany request-delivery correction, the task-level pipeline was
`.github/workflows/mount-batching-task.yml`, bound by its full `candidate_sha`
input to the pushed source. It invokes only `native/test-mount-batching-task.ps1`
on `windows-2025`, installs the exact pinned runtime on the disposable runner,
checks DLL/driver hashes, and incrementally builds the affected library test
target if an existing binary was not supplied. It exercises real mounted-volume
I/O and the standalone read-only Windows checker; it does not build release
artifacts or replace the terminal release transaction below. Its separate
fixture cache survives checker failures and requires matching binary SHA-256
and committed build-input fingerprint before reuse. See
[MOUNT_BATCHING.md](MOUNT_BATCHING.md) for the evidence and acceptance scope.
That historical entrypoint is not an additional gate for the current
optimization batch. Its relevant regression coverage runs inside
`native/test-mount-optimization-task.ps1`, selected by the exact-candidate
`.github/workflows/mount-optimization-task.yml` dispatch on `windows-2025`.
The bulk-access entrypoint prepares the changed pinned recipe, or reuses an
intact recipe-bound cache, in that same job without a workflow change.
Runner labels can move to VS 2026: run `34210045542` did so on 2026-09-08.
When private bytes need preparation, `mount-task-toolchain.ps1` detects VS17 C++
tools and, with the suite's `-InstallRuntime`, installs missing Build Tools from
the fixed SHA-256/signature-verified Microsoft 17.14.39 bootstrapper. It uses a
dedicated runner path, quiet/wait/no-restart and explicit compiler/SDK components,
without altering other VS instances. The builder still verifies the exact
VS2022/v143 provenance; prepared recipe-bound bytes skip this setup.
Ordinary builds and the release wrapper still require committed approved bytes.
Successful acceptance exports the exact DLL/manifest/source archive with the
candidate approval; retain those bytes before the terminal release, which must
not rebuild or substitute the dependency. Its single
entrypoint fetches SHA-pinned Node 24.20.0 x64 (libuv 1.52.1), records the actual
Windows/API behavior, and reuses one source-and-payload-bound incremental library
fixture. It selects only `mount_vault_task` through the actual rooted daemon/TCP
mount path, including the directly affected save/watch behavior, and
records `approval.json` after success. The job timeout is 180 minutes; its one
task invocation has 170 minutes. Use the same entrypoint for relevant fix retries,
not the historical workflow or a second validation pipeline.
See [MOUNT_BULK_ACCESS.md](MOUNT_BULK_ACCESS.md) for the current task's scope;
[MOUNT_VAULT_METADATA.md](MOUNT_VAULT_METADATA.md) records the preceding work.

The search, recursive-navigation and read-access batch (0.5.160) had its own suite,
`native/test-search-recursive-access-task.py` (`search-recursive-access-task.yml`), until
2026-11-07. Its host cases are ordinary crate tests that crates-task runs on Linux and Windows; the
four tests that need real ACL, impersonation-token, junction and process-authenticated
read-helper fixtures (`analytics_access_task_real_denied_directory_locked_files_and_unchanged_acl`,
`analytics_access_task_restricted_identity_never_falls_back_to_process_authority`,
`analytics_access_task_redirect_children_are_traversal_boundaries`,
`search_recursive_access_task_authenticated_helper_reuses_read_handles_in_parent`) run in the Windows
group "Windows access fixtures" of crates-task, which needs the runner's administrator token and
`SeBackupPrivilege`. See [ANALYTICS_ACCESS.md](ANALYTICS_ACCESS.md) and TODO F2.

The historical protected-storage-analysis follow-up had one entrypoint,
`native/test-analytics-access-task.ps1`, selected by the exact-SHA
`analytics-access-task.yml` dispatch on Windows 2025. It requires the runner's
administrator token and `SeBackupPrivilege`, uses owned deny-ACL/junction fixtures,
and reuses the established source-bound library binary cache. It compiles only
the affected incremental library fixture when necessary and selects only
`analytics_access_task`; it did not rerun the mount suite or install Dokany.
The job/task timeouts are 120/110 minutes. An explicitly supplied development
binary must include its source SHA and SHA-256. See
[ANALYTICS_ACCESS.md](ANALYTICS_ACCESS.md) for the scope and remaining acceptance.
Its release follows the completed mount v0.5.152 transaction; never overlap two
artifact-mutating release transactions.

For the sync reliability batch, use only the exact-SHA dispatch
`.github/workflows/sync-reliability-task.yml`. Its single checked-in entrypoint is
`native/test-sync-reliability-task.py`, with native Linux/Windows, an incremental
emulator bridge/APK build, the actual published Android update, and one combined
evaluation. The native hosts reuse the validated RV1 development cache; they do
not build installers, feeds or release artifacts. Each provider pair verifies
actual seed/change/counterchange/no-op bytes through the saved location boundary.
The old published `v0.5.169` worker first executes a normal stored job before the
candidate takes over the same profile. Android development/test APKs select the
existing release certificate only for this explicit task, retaining old app data.
The device stage consumes the final candidate/hash/certificate handoff only
after that build stage succeeds; an intermediate APK manifest is insufficient.
Native test profiles and private legacy-worker working directories are excluded
from report artifacts; only their acceptance results and selected logs are retained.
Live Google Drive requires `SE_DRIVE_TEST_CLIENT_ID` and
`SE_DRIVE_TEST_REFRESH_TOKEN` from authorized Actions secrets; configure
`SE_DRIVE_TEST_CLIENT_SECRET` when that OAuth client requires it. Missing
authorization fails the acceptance rather than skipping it. Native job/task
timeouts are 360/340 minutes; Android build 240/220; device 180/160. Fixes repeat
this same entrypoint when confirmation is required. A missing live authorization
remains an unverified test result and never blocks a release. When the user requests
a release without further tests, use the existing `build.yml` complete-release
transaction directly; do not repeat this suite. The release procedure remains
`native/publish-release-local.ps1`. See the
[sync acceptance plan](plaene/2026-10-04-sync-verlaesslichkeit/abnahme.md).

For the local/Share/cross-remote clipboard repair, use only
`native/test-copy-paste-task.ps1` through the exact-SHA
`.github/workflows/copy-paste-task.yml` Windows 2025 dispatch. It reuses a
source-bound development library binary or the affected incremental library
build; it neither installs Dokany nor builds release artifacts. Its
`copy_paste_task_` cases run sequentially with ignored cases included, isolated
app-data directories, no app-startup daemon/update checks, and loopback-only
Share/HTTP fixtures. The job/entrypoint timeouts are 180/170 minutes. The
entrypoint records source and binary identity in `approval.json`; use that same
suite for relevant fix retries. See [COPY_PASTE_REPAIR.md](COPY_PASTE_REPAIR.md).

The compact desktop GUI correction and Drive scan follow-up (`gui_design_task_`) had the suite
`native/test-gui-design-task.sh` (`gui-design-task.yml`) until 2026-11-07. Fifteen of its nineteen
cases are ordinary crate tests; the four egui harness tests (light and dark, minimum and desktop
window size) run in the crates-task group "GUI layout harness" on Linux with
`SMART_EXPLORER_GUI_TASK=1`; they write one JSON paint dump per view into
`native/target/crates-task-logs/gui-visuals`, which the job uploads. The PNG preview that the old
suite rendered from those dumps (Pillow, NumPy) contained no check and is gone. See the
[desktop correction plan](superpowers/plans/2026-09-15-desktop-gui-correction.md) and
[Drive follow-up evidence](superpowers/plans/2026-09-15-drive-scan-followup.md).

The connection-cleanup / Drive-duplicates / LAN-presence / uplink-sharing batch had the suite
`native/test-lan-cleanup-task.sh` (`lan-cleanup-task.yml`) until 2026-11-07. Its 65 library cases
(`lan_cleanup_task_`, `analytics_access_task_`, six integration tests) are ordinary crate tests that
crates-task runs; the per-batch rustfmt and clippy gates on the changed lines are gone, the rustfmt
and clippy checks left are those of `build.yml`. Formatting and dead-code drift outside a batch
stays tracked as [TODO.md](TODO.md) H1.

For the terminal discoverability / `se update` batch, use only
`native/test-cli-discoverable-update-task.sh` through the exact-SHA
`.github/workflows/cli-discoverable-update-task.yml` Ubuntu dispatch
(job/step timeouts 120/110 minutes, Cargo cache kept on failure). It runs the
`cli_task_` library cases and 17 directly affected integrations (Share stop
barrier, IPC wire and bounds, GUI and Android discovery/status consumers,
updater feed/staging, worker version handshake, CLI surface), builds the
development `se` and `se-share-server`, and runs
`native/test-cli-discoverable-update-e2e.sh`: discoverable offers against a
local Share server (Direct and Room, PIN from argument and stdin, status and
list agreeing, conflict, stop by prefix and all, worker stop, the PIN absent
from every output, log and client file) and `se update` on a terminal-only
installation from a local feed (missing and unusable source, up to date, busy
lock, leftover cleanup, reinstall through a link, worker handed off as
`not_running`/`current`, hash mismatch, a new `se` that does not start, version
mismatch rollback, desktop detection and the refusal without a graphical
session). The `replaced` handoff needs two builds of different versions and is
covered by the handoff decision test instead. It then checks the installer's
update-source rules and gates rustfmt and host/`x86_64-pc-windows-gnu` clippy on
the lines the batch changed. See the
[batch plan](superpowers/plans/2026-09-26-cli-discoverable-update.md).

The sync endpoint / cross-remote compatibility batch and its link/junction follow-up
(`sync_paths_task_`, `sync_links_task_`) had the suite `native/test-sync-paths-task.py`
(`sync-paths-task.yml`) until 2026-11-07. Its directly affected integrations are ordinary crate
tests; the seven tests that need isolated app data and the switches
`SMART_EXPLORER_COPY_PASTE_TASK=1` and `SMART_EXPLORER_ANALYTICS_TASK=1` (all backend pairs,
picker and quick-action provenance, same paths on different remotes, saved local job, real Share
cross-peer sync, partial-result notice, cross-remote counterpart protection) run in the crates-task
group "Sync paths and links" on Linux and Windows. They do not contact users' remote accounts. See
[SYNC_PATH_REPAIR.md](SYNC_PATH_REPAIR.md) and [SYNC_LINK_REPAIR.md](SYNC_LINK_REPAIR.md).

The release is one terminal transaction, started only after the complete task
batch and its single task-level suite are finished. Do not bump the version or
run an exact-candidate verification pipeline by hand first.

For the Windows device-share mount, long-running Direct and storage-analysis regression, use
only `.github/workflows/windows-remote-task.yml` with the full pushed
`candidate_sha`. Its single entrypoint is `native/test-windows-remote-task.ps1`.
It reuses a source/hash-bound development library test binary or incrementally
builds that target once. On Windows 2025 it installs the pinned official Dokany
runtime. It verifies and reuses the committed private DLL when it matches the
current recipe. Its explicit `-PreparePrivateRuntime` mode can prepare a changed
dependency through the existing recipe script in this same job; a separate
recipe-bound cache retains that exact set throughout the fix loop. The DLL and
corresponding-source hashes are included in fixture-cache identity and
`approval.json`. After a successful complete suite, commit the retained
`private-dokany/` evidence set to the approved directory described above.
The suite covers actual
mounted Share access, collision routing and permissions, repair worker lifetime,
live route renewal, bounded handshake admission and fragmented signaling. It
also compares the identical local and Direct analysis worker through the real
GUI-agent/daemon IPC/cache boundary, rejects per-file network traversal, checks
actual counters, partial outcomes, aggregation, cancellation, junction boundaries
and corrupted/truncated result streams. `ANALYSIS_TIMING` in the task log records
local scan, host scan and GUI end-to-end durations separately; no network-wide
speed claim follows from a loopback measurement.
It uses isolated profiles and loopback peers, and performs no release build.
Its task diagnostics retain numeric/hex process exits, Windows crash events,
mount lifecycle traces and native exception evidence. In addition to the
temporary executable-specific WER policy, a SHA-256-pinned, Microsoft-signed
ProcDump attaches only to the owned fixture PID and captures one minidump on an
unhandled exception. The fixture's real exit code controls acceptance; the
monitor is reaped and WER policy removed afterward. Fixture processes omit
credential environment variables. The real volume case includes bounded
repeated private and official create/access/close cycles, concurrent requests
during unmount, private DLL unloading and recovery-marker completion. The
official non-batched runtime keeps its callback code mapped until mount-host
exit because its unmodified shutdown can leave a volume broadcast running;
preflight alone does not pin it. The corrected private runtime drains its
callbacks and unloads normally.
See [the evidence and milestone plan](WINDOWS_REMOTE_REGRESSION.md). Codex must
not invoke this task entrypoint on the workstation.

The combined Direct Android-to-desktop opening and Drive sync conflict repair had the suite
`native/test-direct-open-task.py` (`direct-open-task.yml`) until 2026-11-07. Its focused cases and
integrations are ordinary crate tests, and the Kotlin conflict contract
(`SyncConflictVariantTest`) runs in the JVM unit tests of the crates-task Android part. The ten
`#[ignore]` tests (eight editor/recovery cases of the GUI, two real Direct and Room reconnect cases
through the daemon without replay and with revoked access) run in the crates-task group "Direct
opening and reconnect" on Linux and Windows with isolated app data, `SMART_EXPLORER_COPY_PASTE_TASK=1`
and a Windows credential namespace. This does not emulate Android Doze or a physical Wi-Fi
transition. Evidence and limits are recorded in [the opening plan](DIRECT_REMOTE_OPEN_REPAIR.md) and
[the sync plan](DRIVE_SYNC_DUPLICATES_REPAIR.md).

The mount recovery and oversized read-cache repair had the suite
`native/test-mount-recovery-cache-task.ps1` (`mount-recovery-cache-task.yml`) until 2026-11-07. It
selected 21 ordinary library tests (partial recovery loss, restored payload retry, missing and
corrupt journals, bounded reads of a synthetic 450-GiB file through the rooted daemon/TCP proxy,
unseekable fallback, locked-cache reclamation, startup presentation, the write/delete/replace/pin/space
contracts) that need no Dokany driver; crates-task runs them on Linux and Windows. Scope and evidence:
[mount recovery and cache repair](MOUNT_RECOVERY_CACHE_REPAIR.md).

For remote automation, dispatch `.github/workflows/build.yml` exactly once from
the `main` ref with `complete_release_source_sha` set to the full current
`origin/main` object ID. Leave `verify_release_candidate` and `publish_release`
false. The job rejects a non-`main` ref, a shortened or drifting SHA, and mixed
release modes before the release wrapper runs. It is serialized, has six hours
of job time and 330 minutes for the wrapper, and grants only `contents: write`
and `actions: write`. On the pinned `windows-2025` image it installs the missing
Windows tools, provisions Ubuntu 24.04 as WSL1 through Canonical's SHA-pinned
WSL action, preflights the WSL tools, and invokes only
`native/publish-release-local.ps1`; no YAML step reproduces versioning, build,
staging, tagging, or publication. The Android APK is the one input prepared
before it, by the `android-release-apk` job described in
[Android APK](#android-apk-build-signing-and-feed) below; the wrapper receives
it through `-AndroidApkDirectory` and stages it itself. On this WSL1 path the
Linux desktop app links through gcc and rustc's LLD against the host glibc, and
`native/publish-linux-feed-wsl.sh` packs its relative relocations as DT_RELR and
folds identical functions (`-z pack-relative-relocs`, `--icf=all`): the release
commit carries every feed payload as a git blob, and GitHub refuses blobs above
100 MiB (GH001; v0.5.189 was rejected at 101.96 MiB). The Zig path (glibc 2.17
baseline) has no DT_RELR and keeps the plain link. This is the authoritative unattended path:
the initiating workstation only commits, pushes, dispatches, and monitors;
compilation, packaging, and publication execute on GitHub-hosted runners.

Every completed native implementation batch must produce one complete release.
Real-world tests, live provider credentials, and user testing are never release
prerequisites. If the user requests a release without further tests, dispatch this
same complete-release mode directly; do not run or repeat a task suite. Record any
unverified live behavior without claiming a test pass. Artifact signatures, hashes,
versions, immutable tags, and complete publication remain part of delivery.

Codex leaves release jobs unattended and checks their status at most once every
30 minutes, working on other authorized tasks meanwhile. Do not actively poll
or repeat unchanged release-status messages between checks. This agent-monitoring
cadence does not change the remote wrapper's own subprocess or publication
coordination. A new requested fix may use a separate development branch while a
release runs; do not advance its bound `main` source or start another release
until the preceding transaction has completed.

The job-scoped `GITHUB_TOKEN` needs no repository secret. GitHub deliberately
does not start a second workflow for a tag pushed with that token. Therefore,
only when the wrapper detects this exact GitHub Actions context, it explicitly
dispatches `build.yml` with `publish_release=true` against the candidate tag or
fallback ref, asks the API to return the run ID, and monitors that exact
publication run. The publication consumer still only verifies and publishes
the committed bytes. A recovered remote wrapper reuses and, at most once,
reruns the same exact failed dispatch instead of creating a competing pipeline.
GitHub can briefly return the new run before its tag/SHA binding fields are
fully populated. For only the exact run ID returned by the dispatch call, the
wrapper allows up to two minutes for that initial metadata to settle. A
completed mismatch, an existing mismatched run, or any drift after the exact
binding has appeared still fails closed immediately.
The local wrapper's tag/`release/v*` push behavior is unchanged. These hosted
runner, token-recursion, and dispatch-response details were checked against the
[Windows 2025 image inventory](https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md),
[GitHub token documentation](https://docs.github.com/en/actions/concepts/security/github_token),
the [workflow REST API](https://docs.github.com/en/rest/actions/workflows), and
the official [`actions/checkout` v7 guidance](https://github.com/actions/checkout)
on 2026-08-31. Repository policy must permit the declared job-token writes;
otherwise the wrapper's non-interactive Git preflight or publication dispatch
fails closed.

For a human-operated workstation release, use the same wrapper directly:

1. Run the non-building preflight from the repository's clean, synchronized
   `main` branch:

   ```powershell
   pwsh ./native/publish-release-local.ps1 -CheckEnvOnly
   ```

   The remote `complete-release` job installs NSIS and Strawberry Perl with up to
   three Chocolatey attempts (60 s apart, for transient feed errors) and stops
   before the transaction when `makensis.exe` is still missing. It checks Windows/WSL or Linux cross-build tooling, Rust targets,
   `rustfmt`/Clippy, Zig, NSIS, MinGW, 7-Zip, network access, the active workflow, and
   non-interactive Git write authentication for `main` plus at least one of the
   exact tag or `release/vX.Y.Z` trigger paths. Without `-AndroidApkDirectory`
   it also runs `android/build-release-apk.sh --check-env` in the same WSL/Linux
   environment (see [Android APK](#android-apk-build-signing-and-feed)). The candidate additionally
   requires the committed suite-approved private-DLL/source set described above
   and rejects bootstrap overrides. Resolve every failure before the
   complete build. The HTTPS remote needs a usable Git credential, and the
   long-running REST poll requires `GH_TOKEN`/`GITHUB_TOKEN` or a successful
   `gh auth login`; recovery of a failed tagged run additionally requires
   GitHub Actions write permission on that token. Anonymous API quota is
   deliberately not accepted. Untracked
   files below native, Share-server, agent, root Cargo configuration, or vendored
   dependency build roots are also rejected so release bytes can never depend
   on source absent from the candidate commit. Every Cargo release invocation
   also pins the exact target directory from which its payload is staged.
2. Invoke the same top-level wrapper exactly once without `-CheckEnvOnly`:

   ```powershell
   pwsh ./native/publish-release-local.ps1
   ```

   On Windows it builds Windows locally and Linux through WSL. On Linux/WSL it
   calls the checked-in `native/publish-feed.sh` internally for the complete
   Windows-GNU/Linux cross-build. Before the desktop builds it builds the
   signed Android APK with `android/build-release-apk.sh` in WSL/Linux. Both paths inherit the same
   `release-native/.complete-release.lock`; a direct full invocation of
   `publish-feed.sh` is refused.

   Every canonical Cargo leaf fixes `CARGO_BUILD_JOBS=1`, disables incremental
   compilation, and uses ThinLTO with eight codegen units. These values are not
   ambient tuning knobs: they keep simultaneous compiler and monolithic LLVM
   peaks out of the release transaction. The large Linux build tree additionally
   runs through `native/run-release-memory-bounded.sh`. When systemd scopes are
   available it applies `MemoryHigh=3G`, `MemoryMax=4G`, and `MemorySwapMax=1G`,
   so an exceptional compiler allocation can terminate only that build scope
   rather than displace unrelated desktop processes. Hosts without a usable
   scope print a warning and retain the compiler-level limits.
3. The wrapper owns every remaining step. It bumps the patch version once,
   reuses that version after a pre-tag failure, builds and promotes the complete
   artifact set, verifies the eight desktop feed hashes plus the Android APK
   hash, the installer's embedded
   app/updater/`se`/MCP-launcher bytes and pinned Dokany MSI, the manifest's exact
   source-parent binding, and the
   exact 26 publication assets,
   rejects any build-time drift in tracked sub-workspace lockfiles,
   creates `Release Smart Explorer vX.Y.Z [release candidate]`, fast-forwards
   `main`, and pushes exactly one immutable `vX.Y.Z` tag. If and only if that
   tag push is technically rejected while the remote tag is still absent, the
   same wrapper pushes the exact candidate once to `release/vX.Y.Z` instead and
   follows that mutually exclusive publication run. The marked main-branch
   commit skips its redundant development CI run; the tag run performs the
   static exact committed Linux/Windows candidate gates and publishes the
   GitHub Release. The wrapper polls that exact run, checks all 26 published asset
   digests against the expected committed bytes, and only then reports success.
   Binary and script assets remain byte-exact. For `version.txt`, the verifier
   hashes the canonical UTF-8/LF Git representation so a Windows wrapper's
   pre-commit CRLF working copy cannot cause a false post-publication failure.
4. On Linux the wrapper finally installs from that exact tag with release
   assets required and verifies `se` version and SHA-256. A terminal-only
   installation receives the CLI bundle. If an app already exists beside `se`,
   the same installer receives `--no-gui-start` and replaces the complete bundle,
   so CLI and app remain one verified product generation. The helper owns the
   MCP admission/drain/commit transaction and the version-bound daemon handoff.
   CLI-only installation preserves an existing `update_source.txt`; a complete
   installation writes the repository feed (`https://github.com/<repo>` for
   the default `main` ref), never the release tag or candidate SHA.

`verify_release_candidate=true` and `verify/v*` remain available only when a
user explicitly requests exact-candidate verification without a release. They
must not precede the normal tag publication, because that would create a second
pipeline for the same candidate. Do not manually combine `publish_release`, a
tag push, or a `release/v*` branch with either a local wrapper run or the
`complete_release_source_sha` initiator. The wrapper alone selects its mutually
exclusive publication trigger; on GitHub-hosted automation that trigger is the
one exact internal publication dispatch described above.

The Windows-only diagnostic
`.\native\publish-release-local.ps1 -SkipLinuxFeed` remains non-publishable: it
writes `release-native/windows-partial-vX.Y.Z/` without changing the shared
feed, bumping a version, committing, pushing, or tagging. Linux payload repair
scripts are recovery diagnostics, not alternate complete-release entrypoints.
A failed build may retain an isolated stage for diagnosis; never hand-promote
it. Fix the cause and rerun the top wrapper for the same intended version.
The recovery preflight accepts `Cargo.toml` and `Cargo.lock` only when their
working copies differ from `origin/main` by that exact next patch version; any
dependency, profile, or unrelated lockfile drift fails before a build starts.
It also permits exactly `third-party/rust-crates/THIRD-PARTY-LICENSES.txt` as a
generated recovery input. A new build regenerates and checks that file under
the release lock; the publication helper stages it with the bounded artifact
set and includes it in the same source-parent validation. No directory-wide
`third-party` allowance is granted. The existing `build.yml` publication guard
allows that same exact generated path when verifying the committed candidate.
Before an immutable tag exists, the wrapper recovers that candidate instead of
inventing another patch. Every build records its current source HEAD. Once the
bounded release candidate is committed, the manifest must bind that commit's
sole parent; a replacement build on an interrupted candidate therefore binds
that candidate as the replacement's parent. A later source fix rebuilds the
same intended version. After a tag exists the wrapper never moves or rewrites
it. A second wrapper invocation may retry the first exact workflow run once
through GitHub's existing-run API: an ordinary failure reruns only failed jobs
and their dependents, while a cancelled or otherwise run-wide failure reruns
that same run because it may contain no failed job. The static candidate gate
can safely restage the same committed bytes with overwrite-safe artifact
upload; SHA, ref, and run ID remain unchanged and no competing pipeline is
created. If that unchanged retry also fails, or a
source/artifact correction is required, the wrapper stops; only the latter case
requires the exceptional next patch version. This same-SHA/ref rerun behavior
was checked against the [official GitHub Actions documentation](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs)
on 2026-07-20.

If a `release/vX.Y.Z` fallback run fails its static candidate gate before it
can create the tag, a corrected candidate remains on the same intended version.
The wrapper first retries the tag path. If tags are still blocked, it may
fast-forward that same fallback branch only after proving the old SHA is an
ancestor of the new main candidate, exactly one attributable old run completed
unsuccessfully, and neither the tag nor GitHub Release exists. It never force
pushes or advances a successful, active, unattributable, or already published
fallback.

The cross-platform release wrapper ensures both Linux targets are present: the
desktop app uses
`x86_64-unknown-linux-gnu` with a Zig-pinned glibc 2.17 baseline because winit
loads X11/Wayland libraries dynamically, while the updater, `se`, and Share
server remain standalone `x86_64-unknown-linux-musl` executables. The staged
GUI must create a real window under Xvfb before promotion. Zig also supplies C
dependencies where WSL lacks a system compiler, and the musl linker wrapper
filters the musl-only `-ldl` mismatch. The live feed remains untouched while
either platform build or staged verification is in progress; promotion
failures restore the prior feed and ancillary files.

Every artifact-mutating release path uses the same repository lock:
`release-native/.complete-release.lock`. Its creation is atomic across the
Windows and WSL views of the checkout, so a second release fails before it can
build or promote anything. Clean exits remove it. A hard crash deliberately
leaves owner metadata behind because Windows and WSL PIDs cannot be compared
safely. Verify that no release-related Windows, WSL, or Linux process remains
before deleting only that stale lock file. Failure-retained `.release-stage.*`,
`.complete-release-stage.*`, and Linux candidate paths are ignored by Git and
must not be committed as release assets.

Before cutting a release on a workstation, the fast environment check is:

```powershell
pwsh ./native/publish-release-local.ps1 -CheckEnvOnly
```

When the Linux GUI packaging path changed and a targeted preflight is relevant,
run this before the single complete build:

```bash
native/publish-linux-feed-wsl.sh --check-gui
```

It builds only the GNU/glibc 2.17 desktop target into Cargo's normal target
directory and proves that it opens a real X window. It does not touch or
promote `release-native`, write `version.txt`, or publish anything.

On every ordinary branch push and pull request, `build.yml` runs development
validation on native Windows and Ubuntu/mingw. A pushed candidate whose head
commit message contains `[task candidate]` is the deliberate exception: a marker
in the subject remains effective when the commit also has a body. The ordinary
matrix stays skipped while the one exact-SHA task-level workflow evaluates the
batch. The ordinary matrix otherwise covers formatting, dependency audit,
Windows-target checks, native Windows library and standalone-`se` tests,
all-target host tests (including built-`se` subprocess coverage), Windows
test-harness compilation, clippy, deterministic static-musl `se-agent` bundle
verification, COM DLL checks, share-server checks, and the multi-profile tracked
Share lifecycle. That path may create disposable test binaries, but it never
runs a complete release build, stages or uploads a candidate, creates a tag, or
publishes a GitHub Release.

An explicit `workflow_dispatch` with `verify_release_candidate=true`, or the
non-publishing `verify/v*` push fallback, enables the exact-candidate jobs
without enabling publication when verification without a release was requested.
That explicit verify-only path added the committed Linux, mixed-version, and
Windows Share/Exec lifecycle runs; commit 3f0092b0 (2026-11-02) removed it from
`build.yml`, and `native/test-share-mixed-version-e2e.sh` has had no caller since
(`docs/TODO.md` SHARE-MIXED-VERSION).

An explicit `workflow_dispatch` from `main` with only
`complete_release_source_sha=<full origin/main SHA>` starts the one remote
complete-release transaction. Its SHA gate, pinned Windows/WSL environment,
timeouts, permissions, and wrapper-owned internal publication dispatch are
separate from both ordinary development CI and the verify-only path.

The documented RV1 batch uses one dispatch of `review-task.yml`, with
`candidate_sha` equal to the full pushed checkout SHA. Its single checked-in
entrypoint, `native/test-review-task.sh`, owns the `native`, `android-build` and
`device` stages on Linux, native Windows and the isolated Android emulator.
Only affected development components are built incrementally; validated outputs
are reused, and Linux CLI/server plus emulator APKs have source/SHA-256-bound
handoffs. The Linux stage owns its temporary FAT32, exFAT and FUSE/SFTP mounts;
when its kernel lacks exFAT, the installed exFAT FUSE driver mounts the same
real formatted loop image. The OS adapter derives its storage limits from the
source block device, reports the FUSE exFAT driver's whole-second timestamp
API and keeps FUSE's conservative per-file flush contract. The existing
watch-limit case runs inside that same entrypoint in its own process with a
briefly lowered real UID watch limit; cleanup restores the discovered original
value and all other watch cases retain the normal limit. The device stage owns
its pinned TLS host and actual merge process restart.
Failed runs retain diagnostics and a candidate-bound formatter patch when needed.
Apply fixes, commit/push, and rerun this same suite; no local build/test or extra
verification pipeline belongs to this batch. Once its results pass, the complete
release dispatch above starts the terminal transaction without repeating the suite.

The Windows startup correction after 0.5.170 had the suite `startup-regression-task.yml`
(`native/test-startup-regression-task.py`) until 2026-11-07. Its behavior cases (old directory DACL
on existing jobs and cloud configuration, the real OAuth refresh request) are in case C08 of
`sync-reliability-task.yml`, and so is the hand-off of the published v0.5.169 worker to the current
CLI (`update --complete-install`): C08 downloads that worker from the GitHub Release v0.5.169 with
`gh` (the tags no longer carry builds), as C09 does with the published Android app.

The normal release wrapper does not use the verify-only path. On a human-run
host its one tag push, or its mutually exclusive `release/v*` fallback, starts
the publication consumer; on the GitHub-hosted path the wrapper starts that
same consumer through its one exact internal dispatch after creating the ref.
Both variants run only the static publication consumer: version consistency,
all eight desktop payload hashes plus the Android APK hash, Windows
build-manifest source-parent binding, portable Windows/feed equality, installer payload equality,
ELF linkage, DLL exports, and the exact 26-file map are checked directly from
the candidate commit. The publication job downloads that staged set, fails if
any byte differs from the same commit or any extra/missing asset exists, checks
the nine sidecars again, binds the immutable tag, and uploads those bytes. It
never invokes Cargo, the task-level suite, a GUI/runtime E2E, or another
candidate pipeline. Published app/updater/`se`/MCP-launcher payloads, hashes, and
`version.txt` are therefore byte-identical to the auto-update feed; the
installer, script, DLL, and Share servers are the same statically verified
committed ancillary artifacts.

The Linux installer first tries the verified GitHub Release payloads, so a
terminal-only installation needs no Rust or desktop toolchain:

```bash
curl -fsSL https://raw.githubusercontent.com/b1ue-man/smart-explorer/main/install-linux.sh | sh -s -- --cli-only
```

A terminal-only installation writes `update_source.txt` beside `se` only when
no such file exists (an existing desktop source stays untouched), so
`se update` finds its feed; older terminal-only installations set one with
`se update --source <feed>`.

Before manually removing a Linux installation, run `se share lan uplink disable`
and then `se --lan-uplink-cleanup` as the original installation user while the
binary is still present. The cleanup stops its recorded Internet-sharing session
and removes the Smart Explorer polkit rule; polkit handles any required
authorization. Run these commands without `sudo` so they load that user's
persisted session. `install-linux.sh` installs the app and provides no separate
Linux uninstaller.

If release assets are unavailable it normally falls back to a one-job local
Cargo build. The complete release wrapper pins
`SMART_EXPLORER_RELEASE_TAG=vX.Y.Z` and sets
`SMART_EXPLORER_REQUIRE_RELEASE_ASSETS=1` for its final local CLI update, so that
transaction can neither drift to another `latest` release nor silently compile
different bytes.
The Windows installer registers its exact install directory in the per-user
`PATH`; the helper records ownership so uninstall removes only the component it
added and refuses to delete `se.exe` if safe PATH cleanup fails.

The desktop app embeds the two static-musl SSH-agent payloads from
`native/agent-bin/`. `native/build-agent-bundles.sh` remaps the repository and
Cargo source roots to stable virtual paths and forces its own target directory,
then CI rebuilds both architectures and compares them byte-for-byte with the
committed payloads. Run that script and commit both binaries before a release;
do not bypass the exact-byte guard or copy binaries from an unrelated target
directory. A caller needing custom compiler flags must use an ordinary
diagnostic `cargo build`; the canonical bundle script rejects
`RUSTFLAGS` and `CARGO_ENCODED_RUSTFLAGS` because release payloads must use the
same compiler flags on every machine.

## Optional login services

**Stand 2026-11-14 (E21 bis E23, E42 bis E45; im Arbeitsbaum, Suite und Release offen):** Der Hintergrunddienst richtet den Login-Dienst bei „Bildschirm steuern: Erlauben“ ein, aktualisiert ihn je Version und entfernt ihn nach dem letzten Entzug. Die steuernden Geräte werden dafür über `configuration_runtime.rs` eingespeist (E42). Das Ziel der Maschinenanmeldung kommt über die gekoppelte Share-Sitzung (E43). Eine Betriebssystem-Freigabe für den RDP- und den Login-Schritt fragt einmal; `se rdp host-setup --system <step>` darf mehrfach angegeben werden (E44). Der Windows-Grant-Kanal erhält einen zufälligen Pipe-Namen (E45). Die Skripte und `se login provision` bleiben als Alternative bestehen. Keine Änderung führt einen neuen manuellen Schritt ein.

The exact publication map includes `install-login-service.ps1` and
`install-login-service.sh` from `native/`. The Windows setup also embeds the
PowerShell script next to `se.exe`; the release candidate check extracts it and
compares its SHA-256 with the source asset. Both scripts receive the same
committed-byte and published-digest verification as `install-linux.sh`. They are
administration assets, not additional auto-update payloads.
`.gitattributes` pins both scripts to LF so the Windows candidate digest and
Linux publication bytes agree independently of `core.autocrlf`.

Neither the regular Windows setup nor `install-linux.sh` installs or enables the
privileged login services. On the script path (the alternative to the self-setup), an administrator explicitly downloads the script and
the platform app payload from the same `vX.Y.Z` release and checks the app against
its matching `.sha256` file. `se login provision DIRECTORY --grants-file FILE
--network-file FILE` creates the private configuration bundle and prints the
platform installation command with its required arguments. Replace its
`RELEASE_IMAGE`/`RELEASE_EXE`, `APPROVED_HASH`, `RELEASE_VERSION` and `BUNDLE`
placeholders with those exact inputs. Windows requires an elevated PowerShell;
Linux requires root and invokes
`bash ./install-login-service.sh install RELEASE_IMAGE APPROVED_HASH RELEASE_VERSION BUNDLE/policy.json BUNDLE/machine-key.json BUNDLE/gateway-network.json`. Keep `machine-key.json` private; only the
public machine target is distributed to an authorized viewer.

For an administrative update, repeat that platform's `Install`/`install` command
with the new release image, its approved SHA-256, its exact version and the
intended protected configuration records. Use the already provisioned machine
identity to preserve the machine pin. This is a separate administrative
transaction; the per-user app updater does not replace these services.

An installed gateway whose `gateway-network.json` stores `use_default_relays: true`
(written by an earlier `se login provision`) binds no relays until its network file is written
again. With a steering device (E42, `configuration_runtime.rs`) the service writes the file for
the account that holds the grant (E21, status in TODO SEC-UPDATE-GATEWAY-RELAYS). The gateway
reads no user profile; without that write it keeps direct paths only until the file is replaced
with `provision-network` below.
To refresh only the network configuration, run on the machine whose `se` profile
holds the configured Share server:

`se login provision-network DIRECTORY [--json]`

`DIRECTORY` must be a new directory that is outside the active installation and
the gateway state; the command writes only `DIRECTORY/gateway-network.json`. It
creates no machine identity, policy or target. The command reads the stored
server address `share_server.txt` from the data home of the account that runs it
(Linux: `$XDG_DATA_HOME`, otherwise `$HOME/.local/share`, then `smart_explorer/`),
and a set `SE_SHARE_RELAY_URL` overrides its relays. It requires root on Linux and
an elevated administrator on Windows. Without a configured server the file holds
no relays, so the gateway keeps direct paths. The JSON output (compact with
`--json`) contains `network_file`, `network`, `installed: false`, `linux_update`
and `windows_update`.

Then repeat the platform's install command with the current release image, its
approved SHA-256, its exact version, the policy file that belongs to the installed
machine identity, and the new network file. Linux passes the installed
`machine-key.json` as the 6th argument and the new file as the 7th; Windows omits
`-MachineIdentityFile`, so the installed key stays in use:

`bash ./install-login-service.sh install RELEASE_IMAGE APPROVED_HASH RELEASE_VERSION BUNDLE/policy.json /var/lib/smart-explorer-login-gateway/machine-key.json DIRECTORY/gateway-network.json`

`.\install-login-service.ps1 -Action Install -Image RELEASE_EXE -ExpectedSha256 APPROVED_HASH -Version RELEASE_VERSION -PolicyFile BUNDLE/policy.json -NetworkFile DIRECTORY/gateway-network.json`

The machine pin and the grants do not change. The only change to the network
configuration is the relays of the configured Share server. Without this step
the installed gateway keeps direct paths only.

To remove the services, run `.\install-login-service.ps1 -Action Uninstall` in
elevated PowerShell or `bash ./install-login-service.sh uninstall` as root.
Uninstall stops and removes the managed service registrations. It retains the
protected policy, private machine identity, network configuration and release
generations, so removal does not silently discard grants or change the machine
pin. It is not an instruction to delete those retained records.

The installer verifies the image version, image hash, policy, machine identity
and network bundle before activating services. The host's reported login
capabilities remain authoritative: unsupported secure-desktop, greeter or
session configurations are refused. Publishing these assets does not establish
that every OS login configuration has passed a live test.

## Android APK: build, signing, and feed

The Android app (`android/`, Rust bridge `native/android-bridge`) ships in the
same release transaction as the desktop builds: the update feed and the GitHub
Release carry `smart-explorer-android.apk` plus its `sha256sum`-format sidecar,
whose introduction raised the publication set from 18 to 20 assets. The two
desktop MCP launchers and their sidecars brought the contract to 24; the Windows
and Linux login administration scripts bring the build contract to 26; with the signed manifest pair the published set is 28 (since 2026-11-07).
Distribution is sideload
only (GitHub Release and in-app update); there is no Google Play listing.

**Version.** `versionName` is the `native/Cargo.toml` version and `versionCode`
is `major·1 000 000 + minor·1 000 + patch` (minor and patch stay below 1000).
`android/app/build.gradle.kts` derives both at build time, so the wrapper's
single version bump also versions the APK. Android never installs an older
version over a newer one, so the Android app has no rollback.

**Signing key and certificate.** One stable release key signs every APK; an
APK signed with another key cannot update an installed app. The key is kept
outside the repository, the release owner keeps a backup, and the repository secrets
`ANDROID_KEYSTORE_B64` (base64 of the PKCS#12 keystore),
`ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, and `ANDROID_KEY_PASSWORD`
provide it to CI. `android/release-cert.sha256` pins the SHA-256 fingerprint
of the signing certificate, and the release checks every APK against it.
Replacing the key changes that fingerprint; installed apps then accept no
further update until users reinstall, so it is an exceptional, explicitly
announced change.

**Remote path.** The `complete_release_source_sha` dispatch first runs the
`android-release-apk` job on `ubuntu-24.04` (180-minute job, 160 minutes for
the build step). It binds itself to the same exact `main` source SHA as the
`complete-release` job, dot-sources `native/release-publication.ps1` and
`native/release-version.ps1`, and resolves the wrapper's own Tagged/Bump/Resume
plan:

- when the source is the committed `Release Smart Explorer vX.Y.Z [release
  candidate]` commit of the target version and its feed holds the APK (an
  interrupted, untagged or tagged candidate), the job only re-verifies those
  bytes, because they were built from that same source;
- a tagged candidate without its APK fails, because an immutable tag cannot
  gain a rebuilt asset;
- otherwise it applies the same `Set-NativeVersion` bump or resume to its own
  checkout (never committed) and runs `android/build-release-apk.sh` with the
  keystore decoded into a private temporary directory that the step removes.

`android/build-release-apk.sh` installs the NDK pinned in `android/ndk-version`
when it is missing (r28 and newer produce 16 KB-aligned libraries). In build
mode it first generates and checks the Rust license notices with PowerShell 7
and the pinned cargo-about. The `android` job of `.github/workflows/release.yml`
instead passes `SMART_EXPLORER_PREPARED_RUST_LICENSES_SHA256`, the SHA-256 of
the notices the `prepare` job generated; Bash requires those exact bytes. The
hash binds the prepared bytes; the preceding Generate establishes their
completeness. `--verify` and `--check-env` do not run license
generation and retain their existing Android-tool requirements. Build mode then builds
`native/android-bridge` for `arm64-v8a` and `x86_64` with
`cargo ndk --platform 30`, checks the 16 KB `LOAD` alignment of both libraries,
locates the `rustls-platform-verifier` Maven repository through
`cargo metadata --filter-platform aarch64-linux-android`, and runs the Gradle
wrapper's `:app:assembleRelease`. It then verifies `versionName`/`versionCode`
with `aapt2 dump badging`, the signer with `apksigner verify --print-certs`
against `android/release-cert.sha256`, and both native libraries inside the
APK, and writes `smart-explorer-android.apk` plus `apk-metadata.json`
(`version`, `versionCode`, `sha256`, `certSha256`) as the `android-release-apk`
artifact.

The same verification inspects the existing APK with
`android/check-image-fixture-package.py`: its DEX class definitions and dynamic
JNI exports must exclude `AndroidImageFixtureBridge`. The pinned NDK's
`llvm-nm` is checked during preflight and is also required by `--verify`.
Verification installs/resolves that same NDK when necessary but never rebuilds
the handed-over APK. Debug instrumentation alone enables Cargo feature
`android-instrumentation-fixtures` and uses `src/debug/jniLibs`; release retains
`src/main/jniLibs`. A release-profile Rust build rejects the fixture feature.

`complete-release` runs only after that job succeeded. It downloads the artifact
to `$RUNNER_TEMP` and passes it to the wrapper with `-AndroidApkDirectory`.
Without Android tools, the wrapper checks in its preflight and again before
staging that the directory holds exactly those two files, that the APK's
SHA-256 equals the metadata, that `version`/`versionCode` match its own plan,
and that `certSha256` equals `android/release-cert.sha256`. On the Windows host
the APK and sidecar join the isolated feed that is promoted as one unit. A
reused or tagged candidate instead requires the handed-over APK to equal the
committed feed APK byte for byte.

**Human-operated run.** Without `-AndroidApkDirectory` the wrapper builds the
APK itself through the same script, in WSL on Windows and with `bash` on Linux,
before the desktop builds. That environment needs JDK 17, the Android SDK
(`ANDROID_HOME` or `ANDROID_SDK_ROOT`) with command-line tools and build-tools
(`aapt2`, `apksigner`), `cargo-ndk` 4.1.2, Python 3, and the four signing
variables `ANDROID_KEYSTORE_FILE` (path to the keystore), `ANDROID_KEYSTORE_PASSWORD`,
`ANDROID_KEY_ALIAS`, and `ANDROID_KEY_PASSWORD`. On Windows the wrapper forwards
signing variables set in its own process to WSL through `WSLENV` (the keystore
path is translated), never on a command line. `--check-env` installs only the
pinned NDK and the two Android Rust targets. On a Linux host the checked-in
`native/publish-feed.sh` promotes a feed without the APK; the wrapper then adds
the verified APK and sidecar under the same release lock, before candidate
validation or any commit. A failure there leaves an incomplete candidate that
the next run rebuilds for the same version.

**Update in the app.** The Android app reads `version.txt` from the configured
feed, downloads `smart-explorer-android.apk`, checks its `.sha256`, and hands it
to the system installer; Android itself refuses an APK signed by another key.

## The update feed (what the app reads)

A folder with OS-specific payloads, identical for a local folder or an
http(s)/Git URL — only the transport differs (`updater.rs`'s `Feed` enum):

```
release-native/update-feed/
  version.txt          first line = "X.Y.Z"
  windows-build.manifest   binds source commit + version to all four Windows payload hashes
  smart_explorer.exe   Windows app payload
  smart_explorer.exe.sha256
  smart_explorer_updater.exe   Windows updater helper
  smart_explorer_updater.exe.sha256
  se.exe               Windows terminal companion
  se.exe.sha256
  se-mcp-launcher.exe   Windows verified MCP-generation launcher
  se-mcp-launcher.exe.sha256
  smart_explorer       Linux GNU/glibc desktop app payload (glibc 2.17+)
  smart_explorer.sha256
  smart_explorer_updater       Linux updater helper
  smart_explorer_updater.sha256
  se                   Linux terminal companion
  se.sha256
  se-mcp-launcher       Linux verified MCP-generation launcher
  se-mcp-launcher.sha256
  smart-explorer-android.apk   signed Android app (arm64-v8a, x86_64; Android 11+)
  smart-explorer-android.apk.sha256
```

The Linux desktop payload relies on the normal X11 or Wayland client libraries
provided by desktop distributions. The `--cli-only` installer path needs none
of those GUI libraries because `se` remains a static-musl executable.
The terminal companion carries the MCP server (`se mcp`) and plugin/skill files.
The additional launcher is an independently hashed release payload on both
desktop platforms. The installer and updater use one installation transaction
to stage immutable runtime and launcher generations, verify their executable
contracts and publish `mcp/current.v1.json`. A compatible idle MCP process may
retain its generation; active operations defer the update. Legacy or incompatible
processes retain the ordered stop path. See [AI agent integration](AI_AGENT_PLUGIN.md).

A historical terminal-only updater may replace `se` without creating a managed
installation manifest. That existing path keeps local plugin installation,
configuration output and profile refresh available through the verified CLI
image; it requires neither a bootstrap download nor write access to the
installation directory. A subsequent regular managed
update can install the launcher generation.

The Windows uninstaller retires the owned MCP runtimes, launcher generations and
metadata before removing the main executables. Close the processes belonging
to this installation through their regular shutdown paths. The uninstaller
checks actual process and lifecycle ownership instead of killing every process
with the same executable name. Busy owners, an unfinished update recovery or a
file removal failure retain the uninstall registration and a retryable removal
path. Unknown or modified files in the MCP tree remain intact; the installation
directory is never removed recursively.

The normal update path uses a separate helper installed next to the app binary
(`Smart Explorer Updater.exe` on Windows, `smart_explorer_updater` on Linux) and
the feed also ships the terminal companion (`se.exe` on Windows, `se` on Linux).
For a newer version, the app downloads all four OS-specific payloads into app
data, verifies their required SHA-256 files, and durably records one staging
manifest. No installed file or process changes during this check. The dialog's
**Later** action keeps that exact verified staging; **Discard** removes it;
**Restart now** starts the helper with the window (`--install-mode gui_ack`).

**Automatic updates (plan `docs/plaene/2026-12-03-automatische-updates`).** Every
long-running se process (the `--sync-daemon` worker, the terminal worker, the
`--desktop-shell`, `se mcp`, the explorer window) calls
`updater::auto::spawn_if_due` (`native/crates/engine/src/updater/os/shared/auto.rs`):
at start and then hourly (stamp `auto_update_last.txt` in app data) it starts
`se update --background` detached. That run (`native/crates/cli/src/cli/update_background.rs`,
one at a time through `auto_update.lock`, outcome in `updater.log`) checks the feed,
reuses or creates the signed, hash-bound staging, and installs only when no explorer
window holds `main_window.lock`, the worker reported itself idle (`--apply`: no sync
job, exec job, transfer job or screen session) or no worker runs, no MCP call or job holds `operations.lock`, and no
interactive `se shell` session is open (owner `se shell` in `<app data>/shell-sessions/`).
On a desktop installation it starts the helper with `--install-mode background`:
after the replacement the helper starts the new app with
`--updated --resume-background`, which acknowledges the start, restarts the daemon
(when background sync is on) and the desktop shell (when it is on) and opens no
window; a failure restores the previous app with `--update-rollback --resume-background`.
A terminal-only installation uses the existing in-place `se` replacement with its
worker handoff. Closing the explorer window with a staged update starts the same
background helper. Unsigned releases that need per-version consent are never
installed automatically. The switch „Automatisch aktualisieren“
(`update_startup_check.txt`, `se update --startup-check`) and the rollback pin turn
all of it off. Android checks hourly through WorkManager and installs through a
`PackageInstaller` session (`USER_ACTION_NOT_REQUIRED` from API 31, `GENTLE_UPDATE`
from API 34).
On Linux every staged payload gets mode 0755 after its SHA-256 check: a
download is created without execute bits, and the staged helper is started
directly.

**Terminal update (`se update`).** `--check` reports the running and the feed
version (`--json` for scripts) and changes nothing; without a configured source
it fails with the `se update --source` hint, and `--source` is saved only after
that feed returned a plausible `version.txt`. `se update` resolves the running
`se` to its installed file (Linux follows links such as `~/.local/bin/se`) and
decides by what lies beside it:

- **Terminal-only** (no app beside `se`, e.g. `install-linux.sh --cli-only`):
  the existing per-installation update lock still guards CLI replacement and
  orphan cleanup. The updater downloads and hashes `se` plus the MCP launcher,
  stages an immutable runtime generation, and acquires the installation-wide
  update owner before changing installed files. A managed installation enters
  `prepared`, denies new jobs, drains the operations already admitted, and
  publishes the global update stop. Existing compatible runtime contracts are
  retained only when explicitly verified. The CLI swap preserves permissions,
  verifies its backup, and atomically replaces the installed name. Before its
  first start the new CLI is hashed again; `se update --complete-install
  <version>` must confirm the exact feed version and perform the version-bound
  worker handoff. The generation pointer commits only after those checks.
  Failure restores both CLI and the previous generation when their hashes
  prove that restoration; an unconfirmed crash stays `update_recovery_required`
  until the next update run resumes it (see **Unfinished update transaction**
  below). A genuinely legacy feed without either
  launcher bytes or hash retires a managed generation through the same drain
  transaction. A missing launcher from a feed that requires it is an error.
  `--reinstall` reinstalls the same version; `se update` never downgrades.
  Windows still refuses terminal-only self-replacement of a running `se.exe`.
- **Beside the desktop app** (Linux desktop installation, every Windows
  installation): stage app, helper, `se` and launcher exactly like the app's check and
  start the same hash-bound helper, bound to the app next to `se` with `se` as
  the parent process, with null standard handles (Linux also in its own
  session), so pipes and the terminal are released. After `se` exits the helper
  follows the steps below and starts Smart Explorer. On Linux when neither
  `DISPLAY` nor `WAYLAND_DISPLAY` is set, `se update` passes `--install-mode
  background` so the helper replaces app, updater, `se` and launcher and
  restarts the background worker without opening a window. When `install-linux.sh`
  runs as `root` with a non-world-traversable `HOME` (such as `0700 /root`) and
  `SMART_EXPLORER_INSTALL_DIR` is unset, it installs to a root-owned `0755`
  system directory (`/usr/libexec/smart-explorer`, symlinks in `/usr/local/bin`)
  so both the MCP launcher tree check and `seat0` desktop-streaming privilege
  drop can traverse and execute the installed binaries. The rollback archive of
  the app is labelled with the running `se`'s version, which equals the app's
  version in every installation the installer or updater produced.

**Unfinished update transaction.** An updater that ends before Commit or
Rollback (ended, crashed, or its own rollback failed) leaves
`mcp/update.v1.json` in `prepared` or `stopping`; MCP admission then answers
`update_recovery_required`. The next update run (desktop helper, installer
bundle, terminal-only `se update`) gives the ended owner's process up to 30 s to
exit, hashes the recorded regular files and resumes by what they hold
(`native/crates/engine/src/mcp_launcher/os/shared/recovery.rs`): all previous
content rolls back through the checked recovery and the new update starts;
all target content completes after the start proof as before; any other mix
is refused with each file and the version it holds (`update_recovery_refused`).
The update owner retries its own lock requests for up to 5 s while admission,
launchers, relays or MCP sessions hold a lock for a check. Up to v0.5.198 a
failed rollback at this point was reported as the `runtime_sha256_mismatch` of
the completion check against the unchanged files (field failure 2026-11-17).

The helper's last report stays in `last_updater_error.txt` until a successful
update or **Hinweis ausblenden** on the app's update page. The app's start
notice and update page, `se update` and `se update --check` show its German
reason and the next automatic step (text lines `previous_update_reason`,
`previous_update_next`, `pending_update`; JSON `update_failure`;
`previous_update_error` is unchanged). `se update` exits non-zero before
staging while the unfinished update has no automatic way on, its state is
unreadable, or its updater still runs. A helper that fails at this step
changed no installed file; in the app-acknowledged mode it starts the
unchanged app again (hash-checked) so the app shows the reason. An unfinished
update whose files are already the target of another release than the running
update completes by that release's own runtime contract probe, and the running
update then proceeds from it. A failed stop publication rolls the prepared
transaction back at once (`UpdateTransaction::drain_and_stop`).

The helper's launch protocol is a release compatibility boundary because an
older app downloads the **new** helper before asking it to apply the update.
The current helper therefore retains a fail-closed bridge for the exact
v0.5.119 argument set: it requires the staged app SHA-256, replaces only the app
(v0.5.119 already refreshed the CLI and helper), and refuses every UAC handoff.
The modern helper also fails closed when an apply needs elevation: launching the
replacement GUI from an elevated worker would incorrectly keep the app running
as administrator. Use the matching installer for a protected installation.
Any modern-only argument selects the full transactional parser and a malformed
modern request never downgrades to legacy mode. The bridge waits for the exact
old parent without an arbitrary timeout (v0.5.119 can leave the helper waiting
after **Later**) and serializes duplicate workers for the same target. A worker
retires an older/equal request only after a target-bound completion receipt
proves the installed winner; a newer request rebases on that verified winner
and attempts to apply without ever downgrading it. If the freshly launched
winner still holds the executable, the queued newer worker fails visibly and
retains its payload instead of claiming success. Before replacement, the helper
durably publishes an exclusive target-keyed intent containing the requested
version plus the old and staged SHA-256 values. A helper interrupted between
replacement and status publication therefore cannot let a later stale worker
adopt the new binary as its baseline: the next worker must complete that exact
intent or fail closed and direct the user to the installer. The receipt binds
the target key, version, and app SHA-256; after its first GUI frame the new app
syncs a private sibling, atomically publishes the nonce-bound receipt, then
completes a two-way loopback handshake with the helper. Publishing that receipt
is the irreversible commit point; the helper retains rollback state and the
durable intent until then. Recovery waits for an already running exact target
to publish that receipt and fails closed if it does not; it never launches a
duplicate replacement instance.
Update status/error state is prepared before launch so startup cannot consume
stale state. The acknowledged replacement launch defers abandoned-staging
cleanup until the next ordinary start, allowing queued v0.5.119 workers to
retain their verified payloads. Keep the
legacy-argv, serialization/rebase, durable-intent, completion-receipt,
prelaunch-state, rollback, path-alias, and tamper regressions until the minimum
source is newer than v0.5.119.

The `.sha256` files are integrity checks for broken or partial downloads. They
are not a substitute for code signing. The industry-standard trust path for
Windows distribution is still: sign every release, keep one stable publisher
identity, publish every version as a GitHub Release, and let Windows/AV
reputation build on that identity.

The update **source** the app points at (Sidebar → UPDATE or
`se update --source`, stored as the app data `update_source.txt` in
`%APPDATA%\smart_explorer\` on Windows and `$XDG_DATA_HOME/smart_explorer/` or
`~/.local/share/smart_explorer/` on Linux; without it the installer's
`update_source.txt` beside the executable applies) may be:

- a **GitHub repo link** — `https://github.com/b1ue-man/smart-explorer`
  (translated to the `main` raw feed automatically), **or**
- any **https URL** to a feed folder, **or**
- a **local folder / `\\server\share`** path.

## How the app self-updates (`updater.rs`)

Terminal installations (`se update`, E24): a background worker of the installed version that was running before the update is restarted in the new version (output `replaced`); without a running worker none is started (`not_running`). The legacy launcher refuses unsigned `http://` feeds with `legacy_http_unsigned_refused` (E25); signed `http://` feeds and unsigned `https://` feeds keep their checks.

On every launch (and on "Jetzt prüfen"):
1. resolve the update source; fetch the feed's `version.txt`;
2. if the feed version is **newer** than the running binary (`CARGO_PKG_VERSION`),
   download and hash-verify the OS-specific app/updater/`se`/launcher bundle, persist its
   manifest, and prompt without changing the installation;
3. after explicit consent, preserve in-flight app state, launch the hash-bound
   helper, and close the GUI. The helper waits for that exact parent PID, asks
   the daemon to stop naturally, and refuses to replace while another matching
   app process remains;
4. verify and archive the outgoing app with a SHA-256 sidecar, revalidate every
   staged executable, and reject aliased target/staging/status paths. Replace
   helper, `se`, then app while keeping each installed target name continuously
   populated (`ReplaceFileW` on Windows; verified backup plus atomic rename on
   Linux). Prepare visible status, launch the verified app, and retain rollback
   files until its first GUI frame returns a durable nonce acknowledgement. A
   replacement or acknowledged-launch failure rolls all targets and status back
   and attempts to start the verified previous app;
5. equal/older → up to date. A manual rollback atomically pins the selected
   version and pauses automatic forward checks until "Auf neueste aktualisieren".

So a release is "done" only when, for the new version: `Cargo.toml` = feed
`version.txt` = Windows build manifest = Release tag = installer version = APK
`versionName`; all eight desktop update payload hashes and the APK hash verify;
the manifest's `source_commit` equals the release-candidate commit's sole
parent; and the GitHub Release is visible with the Windows/Linux app, updater,
`se` and MCP-launcher payloads and hashes, the Android APK and its hash, installer,
`install-linux.sh`, `install-login-service.ps1`, `install-login-service.sh`,
context-menu DLL, both share-server payloads, `version.txt`, and (since 2026-11-07) the signed
`release-manifest` and `release-manifest.sig`.

Deploying the share-server payloads: the server needs TCP 51820 (signaling), TCP 51821
(relay) and UDP 7842 (QUIC address discovery) open for IPv4 and IPv6 in every firewall in
front of it. The commands for iptables/ip6tables, nftables, ufw, firewalld and Windows are in
[`SHARE_SERVER.md`](SHARE_SERVER.md), section "Ports and firewall". Without UDP 7842 devices
behind NAT get no public address and connect over the relay; the server logs and reports that
(section "QAD self-check").

### Troubleshooting: socket access denied

If the update check fails with `os error 10013` / "Zugriff auf einen Socket war
aufgrund der Zugriffsrechte des Sockets unzulässig", the GitHub feed can still
be fine. Bitdefender Firewall has blocked Smart Explorer this way before. Check
the Bitdefender/Windows Firewall app rule for `Smart Explorer.exe` and allow
outbound HTTPS to `github.com` and `release-assets.githubusercontent.com` (the
redirect target of release downloads, observed 2026-11-01; installs up to 0.5.190
also `raw.githubusercontent.com`).

## Quick consistency check

```bash
grep '^version' native/Cargo.toml
cat release-native/update-feed/version.txt
ls "release-native/Smart Explorer Setup "*.exe
cd release-native/update-feed && sha256sum -c smart_explorer.exe.sha256 && sha256sum -c smart_explorer_updater.exe.sha256 && sha256sum -c se.exe.sha256 && sha256sum -c smart_explorer.sha256 && sha256sum -c smart_explorer_updater.sha256 && sha256sum -c se.sha256 && sha256sum -c smart-explorer-android.apk.sha256
grep -Fx "version=$(sed -nE 's/^version = \"([^\"]+)\".*/\1/p' ../../native/Cargo.toml | head -1)" windows-build.manifest
grep -Fx "source_commit=$(git -C ../.. rev-parse HEAD^)" windows-build.manifest  # release candidate's exact source parent
git show origin/main:release-native/update-feed/version.txt   # must match, on main
```

## Bitdefender / antivirus trust

The installer cannot reliably or appropriately tell Bitdefender "trust this app"
without the user's action. For Bitdefender Advanced Threat Defense, the user can
add explicit `.exe` exceptions. Add both installed executables if needed:

- `%LOCALAPPDATA%\Programs\Smart Explorer\Smart Explorer.exe`
- `%LOCALAPPDATA%\Programs\Smart Explorer\Smart Explorer Updater.exe`
- `%LOCALAPPDATA%\Programs\Smart Explorer\se.exe`

The updater helper itself does not need outbound network access; it only applies
an already-downloaded staged update. Long-term, the accepted Windows pattern is
code signing every release with a stable publisher identity so SmartScreen and
security products can build reputation across versions.
