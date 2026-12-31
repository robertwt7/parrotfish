// Listens to speech, for Parrotfish. A thin program around whisper.cpp, which runs both Whisper
// and Parakeet. It answers in lines of JSON on stdout, and logs to stderr.
//
//   listen devices
//   listen speech --model silero.bin --audio film.pcm
//   listen words  --family whisper|parakeet --model model.bin --audio film.pcm
//                 [--device 0 | --cpu] [--heads large.v3.turbo] [--threads 8]
//
// Audio is raw: 16-bit little-endian, mono, 16 kHz. `words` loads the model, says {"ready":true},
// and then answers every line on stdin, with times in ms:
//
//   <start> <end> ?            which language is it?
//   <start> <end> <language>   what is said?

#include "ggml-backend.h"
#include "parakeet.h"
#include "whisper.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <map>
#include <sstream>
#include <string>
#include <vector>

#ifdef _WIN32
#include <windows.h>
#endif

static const int RATE = 16000;

static std::string quoted(const std::string & text) {
    std::string out = "\"";
    for (unsigned char c : text) {
        if (c == '"' || c == '\\') {
            out += '\\';
            out += (char) c;
        } else if (c < 0x20) {
            char code[8];
            snprintf(code, sizeof code, "\\u%04x", c);
            out += code;
        } else {
            out += (char) c;
        }
    }
    return out + '"';
}

static void say(const std::string & line) {
    fwrite(line.data(), 1, line.size(), stdout);
    fputc('\n', stdout);
    fflush(stdout);
}

static int fail(const std::string & why) {
    say("{\"error\":" + quoted(why) + "}");
    return 1;
}

/** How many bytes at the end of `text` are the beginning of a character that isn't finished. */
static size_t unfinished(const std::string & text) {
    for (size_t back = 1; back <= 4 && back <= text.size(); ++back) {
        const unsigned char c = text[text.size() - back];
        if ((c & 0xC0) == 0x80) continue;
        const size_t needs = c < 0x80 ? 1 : (c >> 5) == 6 ? 2 : (c >> 4) == 14 ? 3 : (c >> 3) == 30 ? 4 : 1;
        return needs > back ? back : 0;
    }
    return 0;
}

struct Audio {
    std::ifstream file;
    int64_t samples = 0;

    explicit Audio(const std::string & path) : file(path, std::ios::binary) {
        if (!file) return;
        file.seekg(0, std::ios::end);
        samples = (int64_t) file.tellg() / 2;
    }

    std::vector<float> read(int64_t from, int64_t to) {
        from = std::max<int64_t>(0, from);
        to   = std::min(to, samples);
        if (to <= from) return {};
        std::vector<int16_t> raw(to - from);
        file.clear();
        file.seekg(from * 2);
        file.read((char *) raw.data(), (std::streamsize) raw.size() * 2);
        std::vector<float> out(raw.size());
        for (size_t i = 0; i < raw.size(); ++i) out[i] = raw[i] / 32768.0f;
        return out;
    }
};

struct Word {
    std::string text;
    int64_t start, end; // ms in the film
    float p;
};

struct Request {
    long long start = 0, end = 0;
    std::string language;
};

static bool next(Request & r) {
    std::string line;
    while (std::getline(std::cin, line)) {
        std::istringstream in(line);
        if (in >> r.start >> r.end >> r.language) return true;
    }
    return false;
}

/** A token can end in the middle of a character, so such tokens are joined. */
static void add(std::vector<Word> & words, const std::string & text, int64_t start, int64_t end, float p) {
    if (text.empty()) return;
    if (!words.empty() && unfinished(words.back().text)) {
        Word & last = words.back();
        last.text += text;
        last.end = std::max(last.end, end);
        last.p   = std::min(last.p, p);
        return;
    }
    words.push_back({ text, start, end, p });
}

static std::string answer(int64_t start, int64_t end, std::vector<Word> & words) {
    if (!words.empty() && unfinished(words.back().text)) words.pop_back();
    std::ostringstream out;
    out << "{\"start\":" << start << ",\"end\":" << end << ",\"words\":[";
    for (size_t i = 0; i < words.size(); ++i) {
        const Word & w = words[i];
        out << (i ? "," : "") << "{\"text\":" << quoted(w.text) << ",\"start\":" << w.start << ",\"end\":" << w.end
            << ",\"p\":" << std::round(w.p * 1000) / 1000 << "}";
    }
    out << "]}";
    return out.str();
}

static int devices() {
    std::ostringstream out;
    out << "{\"devices\":[";
    int id = 0;
    for (size_t i = 0; i < ggml_backend_dev_count(); ++i) {
        ggml_backend_dev_props props;
        ggml_backend_dev_get_props(ggml_backend_dev_get(i), &props);
        // whisper.cpp counts the same way, so `id` is what --device wants.
        const bool own = props.type == GGML_BACKEND_DEVICE_TYPE_GPU;
        if (!own && props.type != GGML_BACKEND_DEVICE_TYPE_IGPU) continue;
        out << (id ? "," : "") << "{\"id\":" << id << ",\"key\":" << quoted(props.name)
            << ",\"name\":" << quoted(props.description) << ",\"shared\":" << (own ? "false" : "true")
            << ",\"total\":" << props.memory_total << ",\"free\":" << props.memory_free << "}";
        ++id;
    }
    out << "]}";
    say(out.str());
    return 0;
}

/**
 * How likely it is that somebody speaks, in percent, for every 32 ms. And how loud it is, where 100
 * is as loud as it gets and every 1 less is a decibel. What to do with that is decided in Rust. In a film there's music under half of the lines, so silence here proves little.
 */
static int speech(const std::string & model, Audio & audio) {
    whisper_vad_context_params params = whisper_vad_default_context_params();
    params.use_gpu   = false; // Smaller than a photo. Moving it to a graphics card takes longer.
    params.n_threads = 1;     // Two take twice as long, and eight ten times: they mostly wait.
    whisper_vad_context * vad = whisper_vad_init_from_file_with_params(model.c_str(), params);
    if (!vad) return fail("The speech finder could not start.");

    // Whole steps of 32 ms, about a minute at a time. It remembers what it heard before.
    const int64_t part = (int64_t) 512 * 2000;
    whisper_vad_reset_state(vad);
    for (int64_t from = 0; from < audio.samples; from += part) {
        const std::vector<float> samples = audio.read(from, from + part);
        if (!whisper_vad_detect_speech_no_reset(vad, samples.data(), (int) samples.size())) {
            return fail("The speech finder stopped.");
        }
        std::ostringstream out;
        out << "{\"from\":" << from * 1000 / RATE << ",\"speech\":[";
        for (int i = 0; i < whisper_vad_n_probs(vad); ++i) {
            out << (i ? "," : "") << (int) std::lround(whisper_vad_probs(vad)[i] * 100);
        }
        out << "],\"loud\":[";
        for (int i = 0; i < whisper_vad_n_probs(vad); ++i) {
            const size_t begin = (size_t) i * 512, end = std::min(begin + 512, samples.size());
            double power = 0;
            for (size_t s = begin; s < end; ++s) power += samples[s] * samples[s];
            const double db = 10 * std::log10(power / 512 + 1e-10);
            out << (i ? "," : "") << (int) std::lround(std::max(0.0, 100 + db));
        }
        out << "]}";
        say(out.str());
    }
    whisper_vad_free(vad);
    return 0;
}

struct Options {
    std::string family = "whisper", model, audio, heads;
    int  device  = 0;
    int  threads = 8;
    bool cpu     = false;
};

static const std::map<std::string, whisper_alignment_heads_preset> HEADS = {
    { "tiny", WHISPER_AHEADS_TINY },         { "base", WHISPER_AHEADS_BASE },
    { "small", WHISPER_AHEADS_SMALL },       { "medium", WHISPER_AHEADS_MEDIUM },
    { "large.v3", WHISPER_AHEADS_LARGE_V3 }, { "large.v3.turbo", WHISPER_AHEADS_LARGE_V3_TURBO },
};

static int whisper_words(const Options & o, Audio & audio) {
    whisper_context_params params = whisper_context_default_params();
    params.use_gpu    = !o.cpu;
    params.gpu_device = o.device;
    params.flash_attn = true;
    const auto heads = HEADS.find(o.heads);
    if (heads != HEADS.end()) {
        // Which heads of the model look at the sound tells when a word was said.
        params.dtw_token_timestamps = true;
        params.dtw_aheads_preset    = heads->second;
        params.flash_attn           = false; // It hides what those heads look at.
    }
    whisper_context * ctx = whisper_init_from_file_with_params(o.model.c_str(), params);
    if (!ctx) return fail("The model could not be loaded.");
    say("{\"ready\":true}");

    Request ask;
    while (next(ask)) {
        const int64_t start = ask.start, end = ask.end;
        std::vector<float> samples = audio.read(start * RATE / 1000, end * RATE / 1000);
        // Whisper refuses less than a tenth of a second, and guesses at less than one.
        if (samples.size() < (size_t) RATE) samples.resize(RATE, 0.0f);

        if (ask.language == "?") {
            std::vector<float> chances(whisper_lang_max_id() + 1, 0.0f);
            whisper_pcm_to_mel(ctx, samples.data(), (int) samples.size(), o.threads);
            const int id = whisper_lang_auto_detect(ctx, 0, o.threads, chances.data());
            if (id < 0) return fail("The model could not tell the language.");
            say("{\"language\":" + quoted(whisper_lang_str(id)) + ",\"p\":" + std::to_string(chances[id]) + "}");
            continue;
        }

        whisper_full_params how = whisper_full_default_params(WHISPER_SAMPLING_BEAM_SEARCH);
        how.beam_search.beam_size = 5;
        how.n_threads        = o.threads;
        how.language         = ask.language.c_str();
        how.no_context       = true;
        how.token_timestamps = true;
        how.suppress_nst     = true;
        how.print_progress   = false;
        how.print_realtime   = false;
        how.print_timestamps = false;
        if (whisper_full(ctx, how, samples.data(), (int) samples.size()) != 0) {
            return fail("The model stopped while listening.");
        }

        std::vector<Word> words;
        for (int s = 0; s < whisper_full_n_segments(ctx); ++s) {
            for (int t = 0; t < whisper_full_n_tokens(ctx, s); ++t) {
                const whisper_token_data data = whisper_full_get_token_data(ctx, s, t);
                if (data.id >= whisper_token_eot(ctx)) continue;
                int64_t t0 = data.t0, t1 = data.t1;
                if (params.dtw_token_timestamps && data.t_dtw >= 0) {
                    // The moment a token was finished. The next one begins there.
                    t1 = data.t_dtw;
                    t0 = words.empty() ? std::min(t0, t1) : (words.back().end - start) / 10;
                }
                add(words, whisper_full_get_token_text(ctx, s, t), start + t0 * 10, start + t1 * 10, data.p);
            }
        }
        say(answer(start, end, words));
    }
    whisper_free(ctx);
    return 0;
}

static int parakeet_words(const Options & o, Audio & audio) {
    parakeet_context_params params = parakeet_context_default_params();
    params.use_gpu    = !o.cpu;
    params.gpu_device = o.device;
    parakeet_context * ctx = parakeet_init_from_file_with_params(o.model.c_str(), params);
    if (!ctx) return fail("The model could not be loaded.");
    say("{\"ready\":true}");

    Request ask;
    while (next(ask)) {
        const int64_t start = ask.start, end = ask.end;
        std::vector<float> samples = audio.read(start * RATE / 1000, end * RATE / 1000);
        if (samples.size() < (size_t) RATE) samples.resize(RATE, 0.0f);

        parakeet_full_params how = parakeet_full_default_params(PARAKEET_SAMPLING_GREEDY);
        how.n_threads  = o.threads;
        how.no_context = true;
        if (parakeet_full(ctx, how, samples.data(), (int) samples.size()) != 0) {
            return fail("The model stopped while listening.");
        }
        std::vector<Word> words;
        for (int s = 0; s < parakeet_full_n_segments(ctx); ++s) {
            for (int t = 0; t < parakeet_full_n_tokens(ctx, s); ++t) {
                const parakeet_token_data data = parakeet_full_get_token_data(ctx, s, t);
                char text[256];
                const int n = parakeet_token_to_text(parakeet_full_get_token_text(ctx, s, t), false, text, sizeof text);
                if (n <= 0) continue;
                add(words, std::string(text, std::min<size_t>(n, sizeof text - 1)), start + data.t0 * 10,
                    start + data.t1 * 10, data.p);
            }
        }
        say(answer(start, end, words));
    }
    parakeet_free(ctx);
    return 0;
}

int main(int argc, char ** argv) {
#ifdef _WIN32
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX); // No window when it crashes.
#endif
    const std::string task = argc > 1 ? argv[1] : "";
    Options o;
    for (int i = 2; i < argc; ++i) {
        const std::string name = argv[i];
        if (name == "--cpu") {
            o.cpu = true;
            continue;
        }
        if (i + 1 >= argc) return fail("Nothing after " + name);
        const std::string value = argv[++i];
        if (name == "--family") o.family = value;
        else if (name == "--model") o.model = value;
        else if (name == "--audio") o.audio = value;
        else if (name == "--heads") o.heads = value;
        else if (name == "--device") o.device = atoi(value.c_str());
        else if (name == "--threads") o.threads = atoi(value.c_str());
        else return fail("Unknown option " + name);
    }

    ggml_backend_load_all();
    if (task == "devices") return devices();

    Audio audio(o.audio);
    if (!audio.file) return fail("The sound could not be opened.");
    if (task == "speech") return speech(o.model, audio);
    if (task == "words") return o.family == "parakeet" ? parakeet_words(o, audio) : whisper_words(o, audio);
    return fail("listen devices | speech | words");
}
