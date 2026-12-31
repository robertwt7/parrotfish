// What the Rust side sends. Times are in ms.

export interface Language {
  code: string;
  name: string;
  whisper: boolean;
  parakeet: boolean;
  translate: boolean;
}

export type Fit = 'good' | 'slow' | 'no';

export interface Model {
  id: string;
  job: 'speech' | 'translation';
  family: 'whisper' | 'parakeet' | 'hymt';
  name: string;
  maker: string;
  license: string;
  about: string;
  page: string;
  /** In bytes. */
  size: number;
  /** Of the graphics card while it works, in MB. */
  memory: number;
  /** The smallest graphics card for it, in GB. */
  card: number;
  fit: Fit;
  here: boolean;
  chosen: boolean;
  recommended: boolean;
}

export interface Settings {
  models: string | null;
  subtitles: string | null;
  speech: string | null;
  translation: string | null;
  languages: string[];
  original: boolean | null;
}

export interface About {
  version: string;
  card: { name: string; shared: boolean; total: number } | null;
  memory: number;
  languages: Language[];
  models: Model[];
  settings: Settings;
  folder: string;
  space: number | null;
}

export type Source = { kind: 'sound' | 'subtitles'; track: number };

export interface Sound {
  track: number;
  language: string | null;
  title: string | null;
  channels: number;
  main: boolean;
}

export interface Subtitles {
  track: number;
  language: string | null;
  title: string | null;
  text: boolean;
  forced: boolean;
}

export interface Film {
  length: number;
  picture: boolean;
  sounds: Sound[];
  subtitles: Subtitles[];
}

export interface Cue {
  start: number;
  end: number;
  text: string;
  sentence: number;
}

export interface Saved {
  film: string;
  source: Source;
  speech: string | null;
  language: string;
  cues: Cue[];
  translations: Record<string, string[]>;
  files: Record<string, { path: string }>;
}

export interface Found {
  path: string;
  name: string;
  subtitles_only: boolean;
  film: Film | null;
  error: string | null;
  saved: Saved | null;
}

export interface Order {
  film: string;
  source: Source;
  spoken: string | null;
  original: boolean;
  languages: string[];
  again: boolean;
}

export type Stage = 'sound' | 'voice' | 'loading' | 'listening' | 'translating';

export type Step =
  | { kind: 'doing'; stage: Stage; language: string | null; done: number }
  | { kind: 'heard'; cues: Cue[] }
  | { kind: 'lines'; language: string; cues: Cue[] }
  | { kind: 'translated'; language: string; texts: [number, string][] }
  | { kind: 'written'; language: string; path: string };

/** What an order returns when somebody pressed Stop. */
export const STOPPED = 'stopped';
