<p align="center"><img src="brand/parrotfish.svg" alt="" width="200"></p>

# Parrotfish

**Subtitles for your films, in the languages you want, made on your own computer.** Drop in a film. Parrotfish listens to it, writes down what is said and when, and translates it. The files go next to the film, where your player finds them.

![The window, with a film on a bridge in Amsterdam. Below it a Japanese subtitle, and next to it every line in English and Japanese](docs/pictures/film.png)

**[Download for Windows](https://github.com/robertwt7/parrotfish/releases/latest/download/Parrotfish-windows.exe)** (Windows 10 or 11) or **[for Mac](https://github.com/robertwt7/parrotfish/releases/latest/download/Parrotfish-mac.dmg)** (Apple silicon, macOS 13 or later). It's free.

## What it does

- **Many films, many languages, at once.** Drop in a whole folder, choose languages, and leave it alone. It hears 100 languages, and translates into 100.
- **Nothing leaves your computer.** No account and no cloud. It goes online only to download a model you asked for.
- **It uses what is there.** If a film has subtitles inside, they are translated, and nobody has to listen. An `.srt` file works as well.
- **You can correct every line.** Click it, hear it, type. The file changes with it.
- **It never replaces a subtitle file that isn't its own,** and never changes a film. If you like, it makes a copy of the film with the subtitles inside.
- **It remembers.** Add another language next week without listening again. Stop in the middle, and it goes on from there.

![Two films in the list. The map of the first fills in, one row for each language](docs/pictures/working.png)

## What your computer needs

It works without a graphics card, but slowly. With one it's quick: NVIDIA, AMD and Intel on Windows, and the one inside every Mac with Apple silicon. The app knows your card, and says which models fit on it.

| To listen              | Download | Graphics card | Good to know                           |
| ---------------------- | -------- | ------------- | -------------------------------------- |
| Whisper large-v3 turbo | 574 MB   | 4 GB          | 100 languages. The one to begin with   |
| Parakeet TDT 0.6B v3   | 669 MB   | 4 GB          | The fastest. 25 European languages     |
| Whisper large-v3       | 1.1 GB   | 6 GB          | Hears a little more, in twice the time |
| Whisper small          | 190 MB   | 2 GB, or none | For a computer without a graphics card |

| To translate | Download | Graphics card | Good to know                                |
| ------------ | -------- | ------------- | ------------------------------------------- |
| Hy-MT3 7B    | 5.1 GB   | 8 GB          | Sounds like people talking                  |
| Hy-MT3 1.8B  | 1.3 GB   | 4 GB          | Good at plain sentences, stiffer with jokes |
| Hy-MT3 30B   | 19.5 GB  | 24 GB         | The largest. We haven't tried this one      |

On an RTX 3080, a film of 12 minutes took 17 seconds to listen to, and about 6 seconds for each language after the translator was loaded.

## How good is it?

Good enough to follow a film, and not as good as a person. On our test film, a noisy one, it wrote down 9 of 10 words with 5.1 sound, and 8 of 10 with stereo. Shouts and people talking over each other are what it misses. A translator that only reads doesn't see who is speaking, so "you" can come out too polite, or "he" as "she". [docs/DESIGN.md](docs/DESIGN.md) has the numbers.

## The first time

Windows and macOS warn you, because the app isn't signed by a company they know.

- **Windows:** "Windows protected your PC". Choose **More info**, then **Run anyway**.
- **Mac:** open it once, and close the warning. Then go to **System Settings**, **Privacy & Security**, and choose **Open Anyway**.

Then drop in a film. Parrotfish says what it has to download first. If your main disk is small, choose another folder for models in Settings.

## Where it was tried

Windows 11 with an NVIDIA RTX 3080, and on its processor alone. Every version also has to make subtitles in three languages on one of GitHub's Macs, but nobody has used it on a Mac of their own yet. Nobody has tried AMD or Intel cards at all. If you do, [tell us how it went](https://github.com/robertwt7/parrotfish/issues).

## Building it

You need Rust, Node 22 or later, CMake, Ninja and NASM.

```sh
make setup      # packages
make engines    # ffmpeg, whisper.cpp and llama.cpp, for this computer
make check      # everything that has to pass
make window     # the window in a browser, with a pretend film
```

`make installer` builds for Windows, on Linux, with [llvm-mingw](https://github.com/mstorsjo/llvm-mingw), `glslc` and `makensis`, after `make engines-windows`. `make mac` builds for Macs, on a Mac. Run `make` to see the rest.

| Folder    |                                                                                           |
| --------- | ----------------------------------------------------------------------------------------- |
| `core`    | Everything it does, in Rust, without a window                                             |
| `app`     | The app around it, with Tauri                                                             |
| `window`  | What you see, in TypeScript and React                                                     |
| `engines` | How ffmpeg, whisper.cpp and llama.cpp are built, and `listen`, our program on whisper.cpp |

## Thanks

To the people behind [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [llama.cpp](https://github.com/ggml-org/llama.cpp), [ffmpeg](https://ffmpeg.org), [Tauri](https://tauri.app), and to OpenAI, NVIDIA and Tencent for giving their models away. The film in the pictures is [Tears of Steel](https://mango.blender.org), (CC) Blender Foundation.

Apache 2.0. Made by [Sharkware](https://sharkware.dev/parrotfish).
