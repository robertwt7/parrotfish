# Parrotfish: how it works, and why

A parrotfish is a real fish. A parrot repeats what it hears. This one listens to a film and writes it down, in as many languages as you like.

**Who it's for:** someone with films on their own computer and no subtitles in the language they want. They aren't a programmer. They drop in a film, pick languages, and get subtitle files next to the film that their player finds by itself.

**What would make it a failure**, even if it works: subtitles that show up late or early, a film that leaves the computer, a model downloaded that the computer can't run, or an existing subtitle file overwritten.

## What happens to a film

1. **Look.** `ffmpeg` says which sound tracks and which subtitles the file holds.
2. **Take the sound** as 16 kHz mono. The film itself is only read.
3. **Find the speech.** A tiny model (Silero, part of the app) marks where somebody talks. Pieces of at most 28 seconds are cut in the silences between.
4. **Listen.** Whisper or Parakeet writes each piece down, with a time for every word.
5. **Cut into lines.** Words become subtitles: at most two lines, long enough to read, and cut where a sentence or a breath ends.
6. **Translate.** Hy-MT3 translates sentence by sentence, and sees the lines around it. The translation is divided over the same subtitles, so every language has the same timing.
7. **Write** `Film.en.srt`, `Film.id.srt` and so on next to the film.

A film that already has subtitles in it, or an `.srt` file, skips steps 2 to 5.

### Why pieces, and not the whole film at once

Whisper makes things up when it hears music or silence, and drifts when it hears two hours in one go. Giving it only speech stops most of the first, and starting fresh for each piece stops the second. It also means that progress is real, stopping is immediate, and a film can be continued after the computer went off.

## Decided

| Question | Answer |
| --- | --- |
| Name | Parrotfish. Its command, folders and files are called `parrotfish` |
| App | Tauri 2: the work in Rust, the window in TypeScript and React. Subtitles are Arabic, Thai, Japanese and Hindi too, and the web view already on every computer draws all of them, with an input method for each. Pure Rust interfaces don't yet |
| Systems | Windows 10 and 11 (x64), and Macs with Apple silicon |
| Speech | whisper.cpp, which runs both Whisper and Parakeet |
| Translation | llama.cpp with Hy-MT3 from Tencent: Apache 2.0, 102 languages, three sizes. Whisper translates too, but only into English, and its fast model not at all |
| Graphics cards | Vulkan on Windows, so NVIDIA, AMD and Intel all work without a download of their own. Metal on a Mac. The processor when there's nothing else |
| Engines | Programs of their own, started by the app. A graphics driver that falls over takes the engine with it and not the window, and when one ends, all the memory it held is free for the next |
| Models | Downloaded when chosen, from Hugging Face, at a fixed revision and checked against a fixed SHA-256 |
| License | Apache 2.0. ffmpeg is LGPL, a separate program built without its GPL parts |

## Approaches that were left out

- **Python with faster-whisper.** The most common way, and an install of several gigabytes that breaks. CUDA only.
- **One program with both engines linked in.** whisper.cpp and llama.cpp each bring their own version of the same library, and they collide.
- **The ready-made whisper command.** It has no list of graphics cards, starts anew for each piece, and can't give the word times of both models in one format. Our `listen` is one small C++ file on whisper.cpp's public interface instead.
