// Plays the Rust side in a browser, with what the real one made of a real film.

import type { Backend } from '../src/backend';
import type { About, Fit, Found, Language, Model, Saved, Settings, Step } from '../src/types';
import { STOPPED } from '../src/types';
import data from './film.json';

const real = data as unknown as Saved & { found: Found['film'] };
const pictures = Object.fromEntries(
  Object.entries(
    import.meta.glob<string>('./pictures/*.jpg', { eager: true, query: '?url', import: 'default' }),
  ).map(([path, url]) => [Number(path.match(/(\d+)\.jpg/)![1]), url]),
);

// ?models=none, ?card=none, ?old=1, ?slow=5, ?fail=1 in the address change what it plays.
const asked = new URLSearchParams(location.search);
const pace = Number(asked.get('slow') ?? 1);
const wait = (ms: number) => new Promise((done) => setTimeout(done, ms * pace));
const stops = new Set<string>();

const l = (code: string, name: string, parakeet = false): Language => ({
  code,
  name,
  whisper: true,
  parakeet,
  translate: true,
});
const languages = [
  l('ar', 'Arabic'),
  l('zh', 'Chinese'),
  l('zh-TW', 'Chinese (Traditional)'),
  l('nl', 'Dutch', true),
  l('en', 'English', true),
  l('fr', 'French', true),
  l('de', 'German', true),
  l('he', 'Hebrew'),
  l('hi', 'Hindi'),
  l('id', 'Indonesian'),
  l('it', 'Italian', true),
  l('ja', 'Japanese'),
  l('ko', 'Korean'),
  l('fa', 'Persian'),
  l('pl', 'Polish', true),
  l('pt', 'Portuguese', true),
  l('es', 'Spanish', true),
  l('th', 'Thai'),
  l('tr', 'Turkish'),
  l('uk', 'Ukrainian', true),
  l('vi', 'Vietnamese'),
];

const none = asked.get('card') === 'none';
const here = new Set(asked.get('models') === 'none' ? [] : ['whisper-turbo', 'hymt-7b']);
const m = (
  id: string,
  job: Model['job'],
  name: string,
  maker: string,
  about: string,
  size: number,
  memory: number,
  card: number,
  fit: Fit,
) =>
  ({
    id,
    job,
    name,
    maker,
    about,
    size,
    memory,
    card,
    fit: none && fit === 'good' ? 'slow' : fit,
    family: id === 'parakeet' ? 'parakeet' : job === 'speech' ? 'whisper' : 'hymt',
    license: '',
    page: '',
  }) as const;
const models = [
  m(
    'whisper-turbo',
    'speech',
    'Whisper large-v3 turbo',
    'OpenAI',
    'Hears 99 languages, and is nearly as good as the largest Whisper in a fraction of the time. The one to begin with.',
    574041195,
    1170,
    4,
    'good',
  ),
  m(
    'parakeet',
    'speech',
    'Parakeet TDT 0.6B v3',
    'NVIDIA',
    'The fastest, and the most exact about when a word is said. Hears 25 European languages, and nothing else.',
    668757119,
    910,
    4,
    'good',
  ),
  m(
    'whisper-large',
    'speech',
    'Whisper large-v3',
    'OpenAI',
    'The largest Whisper. In our test film it heard a little more than turbo, in twice the time. Try it when turbo misses things.',
    1081140203,
    2810,
    6,
    'good',
  ),
  m(
    'whisper-small',
    'speech',
    'Whisper small',
    'OpenAI',
    "For a computer without a graphics card. Makes more mistakes, most of all when it's noisy.",
    190085487,
    790,
    2,
    'good',
  ),
  m(
    'hymt-7b',
    'translation',
    'Hy-MT3 7B',
    'Tencent',
    'Translates between 102 languages, and sounds like people talking. The one to begin with if your graphics card has 8 GB.',
    5145531232,
    6620,
    8,
    'good',
  ),
  m(
    'hymt-1.8b',
    'translation',
    'Hy-MT3 1.8B',
    'Tencent',
    'The same languages for a smaller computer. Good at plain sentences, and stiffer with jokes and slang.',
    1348432160,
    2150,
    4,
    'good',
  ),
  m(
    'hymt-30b',
    'translation',
    'Hy-MT3 30B',
    'Tencent',
    "The largest, for a graphics card with 24 GB or a Mac with 32 GB. The best of the three by its maker's own tests.",
    19502694048,
    21000,
    24,
    'no',
  ),
];
let settings: Settings = {
  models: null,
  subtitles: null,
  speech: 'whisper-turbo',
  translation: 'hymt-7b',
  languages: asked.has('fresh') ? [] : ['id', 'fr', 'ja'],
  original: null,
};

const FILM = real.film;
const found = (path: string, more: Partial<Found> = {}): Found => ({
  path,
  name: path
    .split('\\')
    .pop()!
    .replace(/\.\w+$/, ''),
  subtitles_only: path.endsWith('.srt'),
  film: real.found,
  error: null,
  saved: null,
  ...more,
});
const sound = (track: number, language: string | null, title: string | null = null) => ({
  track,
  language,
  title,
  channels: 6,
  main: track === 1,
});
export const FILMS: Found[] = [
  found(FILM, { film: { ...real.found!, sounds: [sound(1, 'en')] } }),
  found('D:\\Films\\The Long Way to the Harbour and Back Again, Director’s Cut (1987).mkv', {
    film: {
      length: 8_040_000,
      picture: true,
      sounds: [sound(1, 'ja'), sound(2, 'en', 'Commentary with the director and the ship’s cook')],
      subtitles: [
        { track: 3, language: 'en', title: 'SDH', text: true, forced: false },
        { track: 4, language: 'de', title: null, text: false, forced: false },
      ],
    },
  }),
  found('D:\\Films\\notes.txt', { film: null, error: 'This file could not be read as a film.' }),
];
let dropped: ((paths: string[]) => void) | undefined;
// For the checks: drop(['...']) in the console.
Object.assign(window, { drop: (paths?: string[]) => dropped?.(paths ?? FILMS.map((f) => f.path)) });

export const pretend: Backend = {
  about: async (): Promise<About> => ({
    version: '0.1.0',
    card: none ? null : { name: 'NVIDIA GeForce RTX 3080', shared: false, total: 10765729792 },
    memory: 32e9,
    languages,
    models: models.map((m) => ({
      ...m,
      here: here.has(m.id),
      chosen: [settings.speech, settings.translation].includes(m.id),
      recommended: ['whisper-turbo', 'hymt-7b'].includes(m.id),
    })),
    settings,
    folder: settings.models ?? 'C:\\Users\\You\\AppData\\Local\\dev.sharkware.parrotfish\\models',
    space: asked.has('full') ? 2.1e9 : 212e9,
  }),
  films: async () => (asked.has('old') ? [found(FILM, { film: FILMS[0]!.film, saved: real })] : []),
  look: async (paths) => (
    await wait(150),
    paths.map((p) => FILMS.find((f) => f.path === p) ?? found(p))
  ),
  async make(order, tell) {
    stops.delete('film');
    const step = async (ms: number, s: Step) => {
      if (stops.has('film')) throw STOPPED;
      tell(s);
      await wait(ms);
    };
    if (asked.has('fail'))
      throw 'The translation model could not be loaded. There may not be enough memory for it: close other programs, or choose a smaller model.';
    for (const done of [0, 0.5, 1])
      await step(120, { kind: 'doing', stage: 'sound', language: null, done });
    await step(150, { kind: 'doing', stage: 'voice', language: null, done: 0 });
    await step(200, { kind: 'doing', stage: 'loading', language: null, done: 0 });
    const length = real.found!.length;
    for (let t = 0; t < length; t += 25_000) {
      await step(40, { kind: 'doing', stage: 'listening', language: null, done: t / length });
      const cues = real.cues.filter((c) => c.start >= t && c.start < t + 25_000);
      if (cues.length) await step(0, { kind: 'heard', cues });
    }
    await step(0, { kind: 'lines', language: 'en', cues: real.cues });
    if (order.original)
      await step(0, { kind: 'written', language: 'en', path: real.files.en!.path });
    const translations: Saved['translations'] = {};
    for (const language of order.languages) {
      const texts = real.translations[language] ?? real.cues.map((c) => c.text);
      for (let i = 0; i < texts.length; i += 10) {
        await step(60, { kind: 'doing', stage: 'translating', language, done: i / texts.length });
        await step(0, {
          kind: 'translated',
          language,
          texts: texts.slice(i, i + 10).map((t, n) => [i + n, t]),
        });
      }
      translations[language] = texts;
      await step(0, {
        kind: 'written',
        language,
        path: order.film.replace(/\.\w+$/, `.${language}.srt`),
      });
    }
    const files = Object.fromEntries(
      [...(order.original ? ['en'] : []), ...order.languages].map((l) => [
        l,
        { path: order.film.replace(/\.\w+$/, `.${l}.srt`) },
      ]),
    );
    return { ...real, film: order.film, source: order.source, translations, files };
  },
  stop: async (what) => void stops.add(what),
  async edit(film, language, line, text) {
    const cues = real.cues.map((c, i) => (language === 'en' && i === line ? { ...c, text } : c));
    const translations = Object.fromEntries(
      Object.entries(real.translations).map(([l, t]) => [
        l,
        t.map((s, i) => (l === language && i === line ? text : s)),
      ]),
    );
    Object.assign(real, { cues, translations });
    return { ...real, film };
  },
  forget: async () => {},
  async pack(film, tell) {
    for (let i = 0; i < 10; i++) (tell(i / 10), await wait(80));
    return film.replace(/\.\w+$/, ' (subtitles).mkv');
  },
  async picture(_film, at) {
    const near = Object.keys(pictures)
      .map(Number)
      .sort((a, b) => Math.abs(a - at / 1000) - Math.abs(b - at / 1000))[0]!;
    return (await fetch(pictures[near]!)).blob();
  },
  clip: async () => new Blob(),
  async download(id, tell) {
    stops.delete(id);
    const size = models.find((m) => m.id === id)!.size;
    for (let i = 0; i <= 20; i++) {
      if (stops.has(id)) throw STOPPED;
      tell((size * i) / 20);
      await wait(60);
    }
    here.add(id);
  },
  remove: async (id) => void here.delete(id),
  saveSettings: async (next) => void (settings = next),
  show: async () => {},
  page: async () => {},
  chooseFiles: async () => FILMS.slice(0, 2).map((f) => f.path),
  chooseFolder: async () => 'D:\\Films',
  sure: async () => true,
  onDrop: (_over, drop) => ((dropped = drop), () => {}),
};
