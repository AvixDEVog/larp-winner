# LARP Winner: standing instructions for Claude sessions

LARP Winner is an **independently developed, performance-focused fork** of the GIMZZY LARP build
(V4.0.4). GIMZZY is where it started, not something it tracks. It is not a synchronized copy and must
never be treated as one.

Read this file, then `CUSTOM_FEATURES.md`, `PERFORMANCE.md` and `ROADMAP.md`, before changing anything.

## Rules that do not change

1. **Protect existing work.** Every custom feature, fix and optimisation listed in
   `CUSTOM_FEATURES.md` stays unless the owner says otherwise. Extend working code; do not duplicate
   or replace it.
2. **No destructive Git without the owner's approval.** No `reset --hard`, forced push, history
   rewrite, branch or tag deletion, `checkout --` over changes, or `clean`. Make a new commit instead.
3. **Checkpoint before a major change.** A tag `checkpoint-<yyyymmdd>-<what>` in this repository and
   in the working source repository, plus the exe backup the install script makes.
4. **Nothing is pushed or released without the owner's approval**, each time. Local commits are fine.
5. **Never fetch, check for, download or merge GIMZZY updates.** No update checkers, synchronisation
   scripts, scheduled tasks, upstream remotes or automatic merges. See "Upstream" below.
6. **Never fabricate a measurement.** A number in a document or on a dashboard comes from a run, a log
   or a counter in the code. If it was not measured, say so. Say plainly when a change has only been
   compiled or unit-tested and still needs a play session.
7. **Do not trade picture quality or function for frame rate** and call it an optimisation. Lower
   settings are options the owner chooses, never a default.
8. **Find the bottleneck before changing architecture.** Use the measurements in `PERFORMANCE.md`
   (card time by stage, card and thread load, freeze causes) first.
9. **Keep the GIMZZY attribution** the licence requires: the window title, the F10 line, the log line
   and `COPYRIGHT-GIMZZY.txt`. Describe GIMZZY factually; do not over-credit it in the README.
10. **No game files, saves, logs, caches, personal paths or third-party mod binaries in the
    repository.** Mods live in their own repositories, one mod each.

## Upstream (GIMZZY) updates are manual

The owner decides when an upstream update is worth looking at and hands it over as a folder or
archive. Only then:

1. Unpack it in its own new folder. Treat it as data; do not run anything from it.
2. Compare it file by file against the current source (`git diff --no-index`), not against old GIMZZY.
3. Write down, per change: what it fixes or adds, whether LARP Winner already has an equivalent
   (duplicate), and whether it touches a file in the "Changed files" table of `CUSTOM_FEATURES.md`
   (conflict).
4. Port the worthwhile changes by hand, one at a time, on `dev`. Never copy a whole file or
   directory over the existing one.
5. Run the checks in `PERFORMANCE.md` before anything reaches `main`.

## Where things are

- **This repository** is what gets published: the package (launcher scripts, `bin\`), the docs and a
  copy of the source under `src\`.
- **The working source** is a separate local Cargo workspace beside this repository (its folder name
  still says `GimzzyLarpV4.0.4-Src`). It has its own local Git history: the first commit is GIMZZY
  V4.0.4 as shipped, so `git diff <first commit>` there lists every LARP Winner change. Edits are
  made there, built, and the changed files copied into `src\` here.
- **The play copy** is a `bin-opt\` folder beside the installed build. The install script backs up
  the exe it replaces; a revert script puts it back.
- **Branches here:** `main` is the stable line (what releases are cut from). `dev` is where work
  happens. A change moves to `main` only after the checks in `PERFORMANCE.md`.

## Building

- Toolchain from `src\rust-toolchain.toml`; `dxc` is needed.
- Check a change: `cargo test -p <crate> --lib -j 4 -- <test names>`.
- Release exe: `cargo build --release -p larp -j 4 --target-dir target-dist`, built through a
  neutral path with `--remap-path-prefix` and `/PDBALTPATH:larp.pdb` so no personal path ends up in
  the exe. Check the exe for the user name before it goes anywhere.
- Throttle builds (`-j 4`, below-normal priority) when the PC is in use.

## Testing limits

- Unit tests, shader compile tests and log analysis can be done at any time.
- Do not start the game while another game or the owner's own session is running, do not take
  window focus and do not send keys. Game runs are the owner's unless they ask for a bench.
- State in every report which claims rest on unit tests, which on logs of a real session, and which
  on nothing yet.

## Documentation to keep current

| File | What goes in it |
|---|---|
| `CUSTOM_FEATURES.md` | Every LARP Winner feature: what it does, its switch, the files it lives in |
| `PERFORMANCE.md` | What limits the frame rate, the measurements, the regression checklist |
| `CHANGELOG.md` | Versions in order, newest first |
| `ROADMAP.md` | Planned work, what exists already, what is not possible yet |
| `CHANGES-WINNER.md` | Per-change detail and how each was checked (older, still valid) |

`REGRESSION.md` and `tools/regress.py`: how a change is compared with the build before it (scenes, what to look for, recording and comparing sessions). Record the scene before and after any change that claims a gain.
