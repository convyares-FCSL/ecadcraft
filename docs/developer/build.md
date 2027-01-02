# Building ECAD

How to set up a machine, where builds go, the build profiles, and the notes for Windows, Linux and WSL. Running
and trying the app as a user is in [`../user/quick-start.md`](../user/quick-start.md).

## One workspace

ECAD is one Cargo workspace; build it from the repository's folder. Its `Cargo.toml` holds the `[patch.crates-io]` entries (the
egui and winit forks, and `krilla`).

ECAD is desktop-only: it builds, tests and runs natively on **Windows and Linux**, and there is no web or wasm
build.

## What a build needs

| Need | Notes |
| --- | --- |
| Rust through `rustup` | `rust-toolchain.toml` pins the toolchain (with `rustfmt` and `clippy`), so local builds and CI format and lint with the same Rust; `rustup` installs it on first use. The workspace's minimum is its `rust-version` in `Cargo.toml`. A distribution's packaged Rust may be too old |
| A C compiler and linker | Some dependencies compile C. Linux: `build-essential` (Debian, Ubuntu) and `pkg-config`. Windows: the Visual Studio Build Tools with the "Desktop development with C++" workload (MSVC and a Windows SDK), and the default `x86_64-pc-windows-msvc` toolchain |
| `git`, and network access to github.com and crates.io | First build only: some dependencies are git dependencies on `storytold` repositories |
| Disk | A first build takes several minutes and 6–10 GB with the debug settings below; with full debug info a build folder grew past 25 GB |
| Memory | 8 GB or more: linking the engine and the UI is the heavy step |

On Windows, set `git config core.autocrlf false`: ECAD files are LF.

## Where builds go

Each checkout builds into **its own** folder, so builds running at the same time never mix. Leave
`CARGO_TARGET_DIR` unset: cargo then uses that checkout's own `target` (git-ignored). Do not share one target folder between checkouts or worktrees: a shared folder has
mixed a stale `ecad-model` into another worktree's build.

Two people or agents working in the same checkout share its build, so they do not build at the same time.

Always set:

```sh
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
```

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = "0"; $env:CARGO_PROFILE_TEST_DEBUG = "0"
```

Incremental builds stay on: each checkout's own folder makes them safe, and they are faster.

**Freeing disk.** `cargo xtask clean-builds --root <folder>` deletes `target` in every checkout
directly under `<folder>` and under `<folder>/_tmp`, skipping a build folder that a running cargo, rustc, test or
app is using. It also removes git worktrees whose branch is merged into `origin/dev` (never one with
uncommitted changes, untracked files, ignored files other than its build folders, or an open pull request), and
prints the space freed. `--dry-run` only says what it would do. If it is scheduled to run regularly, a build
folder may be gone the next morning; the next build makes it again.

## sccache

The repository does not configure `sccache` or any other compiler wrapper. Whether to use one is each
developer's choice: set `RUSTC_WRAPPER` in your own environment or your user-level cargo configuration, never in
the repository's `Cargo.toml` or `.cargo/config.toml`.

## Profiles

From `Cargo.toml`:

| Profile | ECAD's own crates | Dependencies |
| --- | --- | --- |
| dev and test | `opt-level = 0`, `debug = "line-tables-only"` (file and line in backtraces) | `opt-level = 2`, `debug = false` |
| release | Cargo's defaults | Cargo's defaults |

**A build for someone else.** `cargo xtask release` builds `ecad-desktop` and `ecad-mcp` into the release folder. A
plain `cargo build --release` writes the full path of every source file into the program, your user name included; this
command gives those folders neutral names, and fails when a program still holds your user folder or the checkout's. It
puts the sample projects in `samples` beside the programs, and with them `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` and `licences.txt`: every package,
font and piece of code in the programs for this system that is another author's, with its full licence texts and those of the Rust standard library.
It stops before it builds when one is missing or not accepted ([`guards.md`](guards.md#licences)). About reads that file; for a build of your own,
`cargo xtask licences --write` puts it in the release folder. `cargo xtask release-plugin` does the same for the
[SolidCraft plugin](../../plugins/solidcraft/README.md#build) and makes its package, with a `licences.txt` of its own. In Windows, Microsoft's runtime is built into the programs, and the
command fails when one still asks for it.

**The files people download.** `cargo xtask package` does that build and makes them, for the system it runs on, in `packages` in the release folder:

| System | Files | Needs |
| --- | --- | --- |
| Windows x64 | `.msi` ([`ecadcraft.wxs`](../../packaging/windows/ecadcraft.wxs) and its [pages](../../packaging/windows/ecadcraft-pages.wxi)) and `-portable.zip` | WiX: `dotnet tool install --global wix --version 5.0.2` |
| Linux x86-64, arm64 | `.tar.gz` and `.deb` ([`packaging/linux`](../../packaging/linux)) | `dpkg-deb` |
| The same, with `--appimage <appimagetool> <runtime>` | `.AppImage` | The two programs of the AppImage project |

Each file is there twice, with the version in its name and without, so that one address can always give the newest. `--built` packs the programs that are
there, and `--out <folder>` puts the files elsewhere. It fails when a file names this computer, your user folder or
the checkout: each is unpacked again and what comes out is read, with its paths and owners, as compressed bytes spell a short name by chance. Programs built on Linux
run where the C library is as new as on the computer that built them, or newer.

- **The installer** is for the person who starts it. For everybody, from a terminal of an administrator: `msiexec /i <file> ALLUSERS=1 MSIINSTALLPERUSER=""`.
  Silently: add `/qn`, which installs the program alone, and `ADDLOCAL=us,example` for the libraries of those files. WiX's own windows are not used: they
  would put its code, which is under the Microsoft Reciprocal License, in the file. Ours are in English only. What is ticked is a part (a feature) of the
  package, so `msiexec /i <file> REMOVE=us` takes one away, and a newer version keeps what there was. With `--no-pages` the installer has none: it
  installs every library, and the program offers none until a person turns it on.
- **The libraries that go along** are in [`packaging/libraries`](../../packaging/libraries): the files, and `libraries.json` with a line for each. A new one
  is a file and a line, no code. `--libraries <folder>` takes them from elsewhere. Packing stops when a file has another SHA-256 or version than its line,
  and when the library says `may_be_shared = "no"`. ISO is in the program and has no line.

  ```json
  { "name": "US", "group": "library", "file": "us.ecadlib", "version": "1.0", "sha256": "…" }
  ```

  `group` is `library` or `manufacturer`. The name of the file is in small letters, digits and `_`, and never changes: by it Windows and the program know the
  library again. The page has room for six libraries beside ISO and seven manufacturers. The programs find them in `libraries` beside them, or in
  `/usr/share/ecadcraft/libraries` for the `.deb`; `installed.json` there says that none is offered at first, and the `.msi` has no such file.
- **AppImage:** it starts with a small program of the AppImage project, the loader, which holds libfuse, under the LGPL. The licences of the loader and
  what is in it are added to the AppImage's own `licences.txt`, so About lists them there. Only the release they were read for is taken
  (`licenses/appimage-runtime-20251108/holds.json`): for a newer one, read its licences and make its folder first.
- **The start script** `ecadcraft` of the `.tar.gz` and the AppImage takes `--install`, `--uninstall` and `--mcp`, which starts `ecad-mcp`.
- **A program's icon, name and version** in Windows come from `apps/windows_resources.rs`.

**A sample project** is a file in the checkout's `samples` folder and its entry in `samples/samples.json`, in the order Home
lists them; no code changes. `about` is one sentence on what it holds:

```json
{ "format": "ecad-samples/1", "samples": [{ "file": "motor.ecadproj", "name": "Motor starter", "about": "One motor with its protection." }] }
```

A sample is read by this build only, so a change of the file format needs it written again; a test opens every sample listed.

- The demo: `cargo xtask demo samples/demo.ecadproj --force`.
- Any other: `cargo xtask sample <name> --force` writes `samples/<name>.ecadproj` from the list `samples/<name>/commands.jsonl`.

The list has one command per line, as the demo's has. A value `"$file:<path>"` in it reads a file beside the list: `.json` as a value, `.csv` as
text, anything else as the bytes of a picture. So a new sample is a folder with its list and an entry, and no code.

`samples/basic/` is the first: `parts.csv` has the part of each device, `tests.json` the tests of its circuit.

ECAD's crates build unoptimised so a change recompiles quickly. Dependencies are optimised once and cached, which
keeps egui and wgpu usable in tests and in the dev app. A test that is too slow at this level goes in the slow set
([`testing.md`](testing.md#the-fast-set-and-the-slow-set)); it is not optimised.

`rustfmt.toml` sets the format (`max_width = 150`); `clippy.toml` allows `unwrap`, `expect`, `panic!`
and indexing in tests only.

### With OPC UA

The desktop program that people get can't reach the OPC UA server of a PLC: that is the feature `opcua` of `ecad-desktop`, off by default until the library it uses
has released two security fixes ([`roadmap.md`](../roadmap.md), SIM-14). To have it:

```sh
cargo run --release -p ecad-desktop --features opcua     # to try it
cargo xtask release --opcua                              # a build for someone else
```

About says so in such a program. A change to the link is checked both ways: `--all-features` as always, and without any,
`cargo clippy --workspace -- -D warnings`, which is the program people get.

## Linux and WSL

```sh
sudo apt-get update && sudo apt-get install -y build-essential pkg-config git curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
. "$HOME/.cargo/env"
cd <checkout>
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo run --release -p ecad-desktop
```

- A build needs no `-dev` system packages: the window libraries (`libxkbcommon`, Wayland, X11, Vulkan or EGL)
  are loaded when the app runs. If a build does report them missing, install `libxkbcommon-dev
  libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`.
- To run the app, the runtime libraries are `libxkbcommon0`, `libvulkan1`, `libegl1` and
  `mesa-vulkan-drivers`.
- The renderer is wgpu. If no window appears or rendering fails, try `WGPU_BACKEND=gl` (or `vulkan`), and report
  the terminal output with `vulkaninfo --summary` and `glxinfo -B`.

**WSL.** Clone inside the Linux file system (your home folder), not under `/mnt/c`: builds on the Windows mount
are much slower. A window needs WSLg, which Windows 11 provides: `echo $WAYLAND_DISPLAY $DISPLAY` prints
something and `/mnt/wslg` exists. Keep `.ecadproj` files in the Linux home folder; file locking and durability on
Windows drives under `/mnt` are not verified. Do not edit in a WSL clone and a Windows clone at once: keep one
for editing and pull into the other.

Before reporting a build problem on Linux, include the output of:

```sh
uname -m; head -4 /etc/os-release; cat /proc/version
nproc; free -h; df -h ~
cc --version | head -1; git --version; rustc -V; cargo -V
echo "DISPLAY=$DISPLAY WAYLAND_DISPLAY=$WAYLAND_DISPLAY XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR"
ls /mnt/wslg 2>/dev/null && echo "WSLg present"
command -v vulkaninfo && vulkaninfo --summary 2>/dev/null | head -20
command -v glxinfo && glxinfo -B 2>/dev/null | head -10
```

Do not assume the architecture (an `x86_64` binary does not run on `aarch64`), a display, Vulkan, or the
distribution.

## Windows

Install Git for Windows, the Visual Studio Build Tools (above) and Rust from <https://rustup.rs>, then open a new
PowerShell window so `cargo` is on the `PATH`.

```powershell
cd <checkout>
$env:CARGO_PROFILE_DEV_DEBUG = "0"; $env:CARGO_PROFILE_TEST_DEBUG = "0"
cargo run --release -p ecad-desktop
```

A release build opens only the app's window, with no console: it shows no console output, also through
`cargo run`. For `--help` and usage errors use a debug build (`cargo run -p ecad-desktop -- --help`) or redirect
the output to a file.

## Running from a build

```sh
cargo run --release -p ecad-desktop                              # a new project
cargo run --release -p ecad-desktop -- <path>.ecadproj           # open a project
cargo run --release -p ecad-desktop -- --snapshots <folder>      # allow exporting inspector snapshots
cargo run --release -p ecad-desktop -- --control <port>          # agent access on for this run (127.0.0.1)
cargo xtask demo [<path>.ecadproj] [--force]                     # write the demo project
cargo xtask readme-shots [--out <folder>]                        # retake the README's pictures from the demo
cargo xtask guide-pictures [--out <folder>]                      # retake the pictures of the user guides
```

`cargo xtask demo` builds the demo project from `examples/demo/commands.jsonl` through `ecad-mcp`'s
`execute` tool, so it never goes stale; an existing file is replaced only with `--force`. Headless and agent use
go through `ecad-mcp` ([`../agents/mcp.md`](../agents/mcp.md)).

`cargo xtask readme-shots` retakes the main README's pictures from the demo: it writes the demo to a scratch
folder, opens it in a release `ecad-desktop` with agent access on a local port, and takes the control page as it
prints (`ui.render` on paper), the window on that page, the panel layout and the parts list (`ui.screenshot`)
into `docs/images`. The picture of Simulation is taken without a window, by a test of `ecad-app`. Run it after a change to the demo or to how pages look.

`cargo xtask guide-pictures` retakes the pictures of the user guides into `docs/images/guides`, without a window
([`../images/README.md`](../images/README.md)).

## Start-up timing

`ECAD_STARTUP_TIMING=1` makes `ecad-desktop` print a mark on stderr at each start-up step (entering `main`,
commands registered, the window and GPU set up, the project opened, the first frame built and presented), then
the GPU adapter and the total, and write the same marks to a new `ecad-startup-<time>.json`. The file goes in
the `--snapshots` folder when one is given, otherwise in the temp folder; the last stderr line says where. Closing
the window before its first frame still writes the marks reached, marked `"complete": false`. Unset, `0` or
`off`: no output and no file, and no cost.

On Linux the marks count from the process's creation; on Windows they count from `main`. A release build on
Windows has no console, so read the JSON file (or redirect stderr from Git Bash).

## Environment variables

| Variable | Effect |
| --- | --- |
| `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` | Smaller build folders; always set |
| `ECAD_STARTUP_TIMING=1` | Start-up marks (above) |
| `ECAD_SAMPLES=1` | Draw the window with one sample per pixel instead of four (to compare frame times, or where a driver draws multisampled windows badly). By default the window asks the graphics adapter for 4× multisampling, so the sheet's lines and text have smooth edges, and uses one sample where the adapter doesn't offer it |
| `ECAD_HOLD_CHECKS=1` | In tests: the kept Checks list held against one made afresh after every commit ([`testing.md`](testing.md#where-tests-go)) |
| `ECAD_VERIFY_INVARIANTS=1` | Verify mode at run time: the full invariant check after every transaction ([`testing.md`](testing.md#where-tests-go)) |
| `ECAD_TESTER_SHOTS=<folder>` | UI tests write their screenshots there |
| `ECAD_TEST_CHILD` | Set by a test for the child process it starts; never set it yourself |
| `WGPU_BACKEND=gl` or `vulkan` | Choose the GPU back end when the default fails |
