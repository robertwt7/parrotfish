// How things are said.

import type { Film, Language, Sound, Subtitles } from './types';
import type { Item } from './films';

export const size = (bytes: number) =>
  bytes >= 1e11
    ? `${Math.round(bytes / 1e9)} GB`
    : bytes >= 1e9
      ? `${(bytes / 1e9).toFixed(1)} GB`
      : `${Math.round(bytes / 1e6)} MB`;

export function time(ms: number) {
  const s = Math.floor(ms / 1000);
  const two = (n: number) => String(n).padStart(2, '0');
  const [h, m] = [Math.floor(s / 3600), Math.floor(s / 60) % 60];
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

export function long(ms: number) {
  const minutes = Math.round(ms / 60000);
  if (minutes < 1) return `${Math.round(ms / 1000)} seconds`;
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

export const nameOf = (languages: Language[], code: string | null) =>
  languages.find((l) => l.code === code)?.name ??
  (code === null || code === 'und' ? 'Unknown language' : code);

/** What people who speak it call it. */
export function ownName(code: string) {
  try {
    const name = new Intl.DisplayNames([code], { type: 'language', fallback: 'none' }).of(code);
    return name ? name.charAt(0).toLocaleUpperCase(code) + name.slice(1) : null;
  } catch {
    return null;
  }
}

const about = (languages: Language[], track: Sound | Subtitles) =>
  [track.language && nameOf(languages, track.language), track.title].filter(Boolean).join(', ');

export function soundName(languages: Language[], film: Film, sound: Sound) {
  const words = about(languages, sound);
  if (film.sounds.length === 1 && !words) return 'Listen to the film';
  return `Listen: ${words || `sound track ${film.sounds.indexOf(sound) + 1}`}`;
}

export function subtitlesName(languages: Language[], film: Film, subtitles: Subtitles) {
  const words = about(languages, subtitles) || `track ${film.subtitles.indexOf(subtitles) + 1}`;
  if (!subtitles.text) return `Its subtitles: ${words} (pictures, can't be read)`;
  return `Its subtitles: ${words}${subtitles.forced ? ' (only parts)' : ''}`;
}

export function doing(languages: Language[], item: Item) {
  const { doing } = item;
  if (!doing) return 'Starting';
  const percent = ` ${Math.floor(doing.done * 100)}%`;
  switch (doing.stage) {
    case 'sound':
      return `Taking the sound${percent}`;
    case 'voice':
      return 'Finding the voices';
    case 'loading':
      return 'Loading the model';
    case 'listening':
      return `Listening${percent}`;
    case 'translating':
      return `Translating into ${nameOf(languages, doing.language)}${percent}`;
  }
}

export const list = (words: string[]) => new Intl.ListFormat('en').format(words);

export const file = (path: string) => path.split(/[\\/]/).pop() ?? path;
