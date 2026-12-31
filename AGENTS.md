# Parrotfish

A desktop app that listens to films and writes subtitles in many languages, all on the person's own computer. `README.md` says what it does and how to build it.

## Decided

`docs/DESIGN.md` has the table with the reasons. In short: Tauri 2 with Rust and React, whisper.cpp and llama.cpp and ffmpeg as programs of their own, Vulkan on Windows and Metal on Macs, models from Hugging Face when somebody asks for them. Its web page is sharkware.dev/parrotfish, in the repository `../sharkware`, under `apps/web/app/parrotfish`.

## Rules that must hold

- **A film is only read.** A subtitle file that isn't ours is never replaced: `write_file` in `core/src/store.rs`, with its tests.
- **Nothing leaves the computer.** The only address is that of a model somebody asked for. No tracking, no account, no update check. ffmpeg is built without network, and the translator answers only this computer, with a new key each time.
- **Every model is pinned** to a revision and a SHA-256. `memory` is measured, never guessed, or the text says so.
- **No engine stays behind** when the app ends, stops or crashes. Windows does it with a job object, macOS with the shell in `translate.rs`.
- **The model hears everything.** The voice finder judges afterwards, and never decides what gets heard. Gating on it found 69% of the words, against 85%.
- **Every language of a film has the same timing.** Translations are divided over the subtitles of the original.
- **Adding a language never listens again**, because somebody may have corrected lines.
- **Saves outlive updates.** New fields in `store.rs` get `#[serde(default)]`. Never rename the identifier `dev.sharkware.parrotfish`: models of many gigabytes are in a folder of that name.
- **The names of the two downloads never change**: `Parrotfish-windows.exe` and `Parrotfish-mac.dmg`. The web page links to them.
- Text that people read uses plain words and short sentences, and claims only what the app does. Errors say what to do next.

## Good to know

- `window/pretend` plays the Rust side in a browser, with real results. It isn't in the app. Its address takes `?models=none`, `?card=none`, `?old`, `?slow=5`, `?fail`, `?full` and `?fresh`.
- The app itself can't be built for Linux here, so `make check` leaves it out. `make lint-windows` covers it.
- The window runs in Edge's WebView2, which is always the newest, and in Safari's WebKit on a Mac, which can be years old. Both have broken it already: a browser method that began to return a promise, which React then called, and `content-visibility`, which makes WebKit miss clicks. Look at `make check-window` in WebKit too when you can.
- `PARROTFISH_DATA` moves the app's folder, to try things without touching somebody's films and models. `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` lets Playwright drive the real window on Windows.
- `core/examples/subtitles.rs` runs a film without a window.
- `tools/mac-try.sh` is how we know that the Mac app works: GitHub's Mac says a sentence, makes subtitles of it with the app from the .dmg, and reads what the window shows. What it found is on the page of the run, for everybody to see.
- On a Mac, the programs for its graphics are compiled into `default.metallib` by `engines/build.sh`, for macOS 13. Without that file every start takes seconds longer.
- The installer has to carry `WebView2Loader.dll`, which Tauri forgets for our compiler. `tools/windows.sh` puts it in and checks.
- Loading large models makes Windows grow its page file by many gigabytes, on C:.
- The speech finder is fastest with one thread. With eight it's ten times slower.

## Checks

`make check` before every commit, with `make engines` done once, or the tests of real sound are skipped. Besides that:

| Changed                             | Also                                                                                                          |
| ----------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| `app/` or anything `cfg(windows)`   | `make lint-windows`, then `make installer`, and try it on Windows                                             |
| `engines/`                          | Build for Windows as well, and run a film through it                                                          |
| How lines are heard or cut          | A whole film with `core/examples/subtitles.rs`, and read the result. Tests don't know what a good subtitle is |
| The window                          | The pictures in `dist/pictures`, every one                                                                    |
| `brand/`                            | `make icons`                                                                                                  |
| What it does, or where it was tried | `README.md`, and the page in `../sharkware`                                                                   |

Say which systems and graphics cards something was really tried on. The README has the list.

## Releases

The owner runs these. They publish, so an agent doesn't.

1. Every change to the code on main makes "Release" under Actions build both and start them, without releasing anything. Wait until it is green. The files are at the bottom of its page, so try the Mac app on a Mac.
2. `make release VERSION=0.1.0` checks everything, tags and pushes, after asking.
3. GitHub builds both, installs and starts them, and makes the release.
4. The page on sharkware.dev goes online after that, because its buttons point at the newest release.

The release notes are `docs/releases/v0.1.0.md`, with the version as its name. Without such a file they are the subjects of the commits since the last tag, so write those for the people who use Parrotfish.

## Working with the owner

- Commit at every checkpoint without asking. Add files by name. Messages say why, in the imperative, and carry no co-author or AI credit.
- Leave pushing, remotes and releases to the owner.
- When a decision changes, change this file or `docs/DESIGN.md` in the same commit.
