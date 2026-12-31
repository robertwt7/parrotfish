// Everything the window asks of the Rust side.

import { Channel, invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { ask, open } from '@tauri-apps/plugin-dialog';
import type { About, Found, Order, Saved, Settings, Step } from './types';

export interface Backend {
  about(): Promise<About>;
  films(): Promise<Found[]>;
  look(paths: string[]): Promise<Found[]>;
  make(order: Order, tell: (step: Step) => void): Promise<Saved>;
  stop(what: string): Promise<void>;
  edit(film: string, language: string, line: number, text: string): Promise<Saved>;
  forget(film: string): Promise<void>;
  pack(film: string, tell: (done: number) => void): Promise<string>;
  picture(film: string, at: number, width: number): Promise<Blob>;
  clip(film: string, track: number, from: number, to: number): Promise<Blob>;
  download(model: string, tell: (bytes: number) => void): Promise<void>;
  remove(model: string): Promise<void>;
  saveSettings(settings: Settings): Promise<void>;
  show(path: string): Promise<void>;
  page(model: string): Promise<void>;
  chooseFiles(): Promise<string[]>;
  chooseFolder(title: string): Promise<string | null>;
  sure(question: string, yes: string): Promise<boolean>;
  /** Calls `over` while files hover above the window, and `drop` with their paths. */
  onDrop(over: (is: boolean) => void, drop: (paths: string[]) => void): () => void;
}

const channel = <T>(tell: (value: T) => void) => {
  const channel = new Channel<T>();
  channel.onmessage = tell;
  return channel;
};

const FILMS = 'mkv mp4 m4v mov avi webm wmv ts m2ts mts mpg mpeg flv ogv 3gp vob'.split(' ');
const OTHERS = 'srt vtt ass ssa mp3 m4a wav flac ogg opus aac'.split(' ');

const tauri: Backend = {
  about: () => invoke('about'),
  films: () => invoke('films'),
  look: (paths) => invoke('look', { paths }),
  make: (order, tell) => invoke('make', { order, tell: channel(tell) }),
  stop: (what) => invoke('stop', { what }),
  edit: (film, language, line, text) => invoke('edit', { film, language, line, text }),
  forget: (film) => invoke('forget', { film }),
  pack: (film, tell) => invoke('pack', { film, tell: channel(tell) }),
  picture: async (film, at, width) =>
    new Blob([await invoke<ArrayBuffer>('picture', { film, at: Math.round(at), width })], {
      type: 'image/jpeg',
    }),
  clip: async (film, track, from, to) =>
    new Blob(
      [
        await invoke<ArrayBuffer>('clip', {
          film,
          track,
          from: Math.round(from),
          to: Math.round(to),
        }),
      ],
      {
        type: 'audio/wav',
      },
    ),
  download: (model, tell) => invoke('download', { model, tell: channel(tell) }),
  remove: (model) => invoke('remove', { model }),
  saveSettings: (settings) => invoke('save_settings', { settings }),
  show: (path) => invoke('show', { path }),
  page: (model) => invoke('page', { model }),
  chooseFiles: async () =>
    (await open({
      multiple: true,
      title: 'Choose films',
      filters: [
        { name: 'Films, sound and subtitles', extensions: [...FILMS, ...OTHERS] },
        { name: 'All files', extensions: ['*'] },
      ],
    })) ?? [],
  chooseFolder: (title) => open({ directory: true, title }),
  sure: (question, yes) =>
    ask(question, { title: 'Parrotfish', kind: 'warning', okLabel: yes, cancelLabel: 'Cancel' }),
  onDrop(over, drop) {
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      over(payload.type === 'enter' || payload.type === 'over');
      if (payload.type === 'drop') drop(payload.paths);
    });
    return () => void listening.then((end) => end());
  },
};

/** In a browser there's no Rust side, so `make window` and the checks play with a pretend one. */
export const backend: Backend =
  import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)
    ? (await import('../pretend/backend')).pretend
    : tauri;
