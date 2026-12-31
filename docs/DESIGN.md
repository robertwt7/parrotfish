# Parrotfish: how it works, and why

A parrotfish is a real fish. A parrot repeats what it hears. This one listens to a film and writes it down, in as many languages as you like.

**Who it's for:** someone with films on their own computer and no subtitles in the language they want. They aren't a programmer. They drop in a film, pick languages, and get subtitle files next to the film that their player finds by itself.

**What would make it a failure**, even if it works: subtitles that show up late or early, a film that leaves the computer, a model downloaded that the computer can't run, or an existing subtitle file overwritten.

## What happens to a film

1. **Look.** `ffprobe` says which sound tracks and which subtitles the file holds. Subtitles that are text and complete are the best source there is, so they are chosen first, and steps 2 to 5 fall away. Those of a Blu-ray are pictures, and the window says that they can't be read.
2. **Take the sound** as 16 kHz mono. The film itself is only read. With 5.1 sound only the middle loudspeaker is taken, where the voices are, unless it is silent. Sound that begins late or has holes is filled with silence, so that a moment in the sound is the same moment in the film.
3. **Find the voices.** A tiny model (Silero, part of the app) says for every 32 ms how likely it is that somebody speaks. The whole film is cut into pieces of 15 to 28 seconds, where it is quietest.
4. **Listen.** Whisper or Parakeet writes each piece down, with a time for every word.
5. **Cut into lines.** Words become subtitles: at most two lines, long enough to read, and cut where a sentence or a breath ends.
6. **Translate.** Hy-MT3 translates ten sentences at a time, and sees the four before them. It can only answer in a fixed shape, so no line goes missing. The translation is divided over the same subtitles, so every language has the same timing.
7. **Write** `Film.en.srt`, `Film.id.srt` and so on next to the film. When that name is taken by a file that isn't ours, it becomes `Film.Parrotfish.en.srt`.

What was heard is kept, so another language can be added later without listening again, and a film goes on where it was stopped.

### Why it listens to everything

The usual advice is to give Whisper only the parts where a voice was found. On our test film that found 69% of the words, against 85% when it hears everything: people talk over music, engines and shots, and the voice finder is deaf there. So the model hears everything, and the voice finder is only a judge afterwards:

- A sentence where nobody seems to speak is dropped, unless the model is sure of it. That is where Whisper invents things, such as "Thank you."
- Where there is certainly a voice and the model wrote nothing, it listens to that moment again.
- When the text has no full stops, or goes in circles, the model lost its way, mostly after a long silence. Then it hears only the parts with a voice.
- Nobody says a sentence in a fifth of a second.

### What we measured

One film, _Tears of Steel_, 12 minutes, against its human subtitles, on an RTX 3080. The words that were found in the right place, with 5.1 sound and with stereo, and the time from the film to the English file:

| Model                  | 5.1 | Stereo | Time |
| ---------------------- | --- | ------ | ---- |
| Whisper large-v3       | 93% | 80%    | 32 s |
| Whisper large-v3 turbo | 90% | 83%    | 17 s |
| Parakeet TDT 0.6B v3   | 88% | 80%    | 8 s  |
| Whisper small          | 88% | 78%    | 18 s |

It's an action film with little talking and much noise. Most of what's missing are shouts. Half of the lines begin within a fifth of a second of the human ones.

Translations were compared with human ones too. Ten sentences together came out better than one at a time, and 25 no better than ten. Earlier text as a hint for Whisper made it a little worse.

`tools/` has no script for this, because the film and its subtitles aren't ours to put here. They are at [mango.blender.org](https://mango.blender.org), and `core/examples/subtitles.rs` runs a film without the window.

### How large a graphics card

`memory` in `core/src/models.rs` is what a model really took while it worked, measured. `card` is the smallest card to buy for it, with room for a screen and a browser. The 30B is the exception: nobody has tried it here, and its numbers are worked out from its size.

## Decided

| Question       | Answer                                                                                                                                                                                                                                         |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Name           | Parrotfish. Its command, folders and files are called `parrotfish`                                                                                                                                                                             |
| App            | Tauri 2: the work in Rust, the window in TypeScript and React. Subtitles are Arabic, Thai, Japanese and Hindi too, and the web view already on every computer draws all of them, with an input method for each. Pure Rust interfaces don't yet |
| Systems        | Windows 10 and 11 (x64), and Macs with Apple silicon                                                                                                                                                                                           |
| Speech         | whisper.cpp, which runs both Whisper and Parakeet                                                                                                                                                                                              |
| Translation    | llama.cpp with Hy-MT3 from Tencent: Apache 2.0, three sizes, and 100 of our languages. Whisper translates too, but only into English, and its fast model not at all                                                                            |
| Graphics cards | Vulkan on Windows, so NVIDIA, AMD and Intel all work without a download of their own. Metal on a Mac. The processor when there's nothing else                                                                                                  |
| Engines        | Programs of their own, started by the app. A graphics driver that falls over takes the engine with it and not the window, and when one ends, all the memory it held is free for the next                                                       |
| Models         | Downloaded when chosen, from Hugging Face, at a fixed revision and checked against a fixed SHA-256                                                                                                                                             |
| License        | Apache 2.0. ffmpeg is LGPL, a separate program built without its GPL parts                                                                                                                                                                     |

## The window

- **A film is a map.** From left to right the whole film, with a bar wherever somebody speaks, and a row for each language. It fills in while the work goes on, so there is no other progress bar. It is the one thing that stands out, and everything around it is quiet.
- **Colours of the fish**, in the water it lives in: `#0b4654` water, `#073642` deep, `#19c3b2` scales, `#ffd23f` beak, `#ff6b7a` cheek, `#effbf7` foam. Yellow is only for the one button that begins or stops the work, for what is being edited, and as a language's colour in the map.
- **Letters**: Dela Gothic One for the name and the titles of pages, Atkinson Hyperlegible Next for the rest. Subtitles fall back on the fonts of the computer, which has every script.
- **The logo** is a parrotfish whose stripes are two lines of a subtitle. `brand/small.svg` has one, for 32 pixels and less.

## Approaches that were left out

- **faster-whisper with its voice filter**, translation in batches of 30 to 50, and subtitles inside the film as the only result. It's common advice. The first needs an NVIDIA card and loses quiet speech, larger batches translated no better, and a file next to the film is what every player finds. A copy with the subtitles inside is one button away.

- **Python with faster-whisper.** The most common way, and an install of several gigabytes that breaks. CUDA only.
- **One program with both engines linked in.** whisper.cpp and llama.cpp each bring their own version of the same library, and they collide.
- **The ready-made whisper command.** It has no list of graphics cards, starts anew for each piece, and can't give the word times of both models in one format. Our `listen` is one small C++ file on whisper.cpp's public interface instead.
