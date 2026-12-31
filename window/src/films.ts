// The films in the window, and the order they are done in.

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { backend } from './backend';
import type { Cue, Film, Found, Order, Saved, Source, Stage } from './types';
import { STOPPED } from './types';

export type State = 'ready' | 'waiting' | 'working' | 'done' | 'failed';

export interface Item {
  found: Found;
  source: Source;
  /** Null is for the model to find out. */
  spoken: string | null;
  state: State;
  /** It was done before this window opened. */
  old: boolean;
  /** Hear it once more, although there is something already. */
  again?: boolean;
  /** What is being made, or was asked for. */
  wanted: string[];
  doing?: { stage: Stage; language: string | null; done: number };
  /** What there is so far. */
  language: string | null;
  cues: Cue[];
  texts: Record<string, (string | undefined)[]>;
  files: Record<string, string>;
  problem?: string;
}

const NOTHING: Film = { length: 0, picture: false, sounds: [], subtitles: [] };

export const film = (item: Item) => item.found.film ?? NOTHING;

/** The film's own subtitles are better than anything a model hears, if they are of all that's said. */
function bestSource(film: Film): Source {
  const sound = film.sounds.find((s) => s.main) ?? film.sounds[0];
  const usable = film.subtitles.filter((s) => s.text && !s.forced);
  const own =
    usable.find((s) => s.language && s.language === sound?.language) ??
    usable.find((s) => s.language === 'en') ??
    usable[0];
  if (own) return { kind: 'subtitles', track: own.track };
  return { kind: 'sound', track: sound?.track ?? 0 };
}

const has = (saved: Saved | null) => ({
  language: saved?.language ?? null,
  cues: saved?.cues ?? [],
  texts: { ...saved?.translations },
  files: Object.fromEntries(
    Object.entries(saved?.files ?? {}).map(([language, file]) => [language, file.path]),
  ),
});

function item(found: Found, old: boolean): Item {
  return {
    found,
    source: found.saved?.source ?? bestSource(found.film ?? NOTHING),
    spoken: null,
    state: found.error ? 'failed' : old ? 'done' : 'ready',
    old,
    wanted: [],
    problem: found.error ?? undefined,
    ...has(found.saved),
  };
}

export function useFilms() {
  const [items, setItems] = useState<Item[]>([]);
  const [busy, setBusy] = useState(false);
  const [stopping, setStopping] = useState(false);
  // The loop below lives longer than one drawing of the window, so it reads from here.
  const latest = useRef(items);
  const running = useRef(false);

  const change = useCallback((next: (items: Item[]) => Item[]) => {
    latest.current = next(latest.current);
    setItems(latest.current);
  }, []);
  const update = useCallback(
    (path: string, next: Partial<Item> | ((item: Item) => Partial<Item>)) =>
      change((items) =>
        items.map((i) =>
          i.found.path === path ? { ...i, ...(typeof next === 'function' ? next(i) : next) } : i,
        ),
      ),
    [change],
  );

  useEffect(() => {
    void backend
      .films()
      .then((films) =>
        change((items) => [
          ...items,
          ...films
            .filter((f) => !items.some((i) => i.found.path === f.path))
            .map((f) => item(f, true)),
        ]),
      );
  }, [change]);

  const add = useCallback(
    async (paths: string[]) => {
      const found = await backend.look(paths);
      change((items) => {
        const busy = (f: Found) =>
          items.some((i) => i.found.path === f.path && ['waiting', 'working'].includes(i.state));
        const fresh = found.filter((f) => !busy(f)).map((f) => item(f, false));
        return [
          ...items.filter((i) => !fresh.some((f) => f.found.path === i.found.path)),
          ...fresh,
        ];
      });
      return found.length;
    },
    [change],
  );

  const work = useCallback(async () => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    for (;;) {
      const next = latest.current.find((i) => i.state === 'waiting');
      if (!next) break;
      const { path } = next.found;
      update(path, { state: 'working', again: false, problem: undefined, doing: undefined });
      const order: Order = {
        film: path,
        source: next.source,
        spoken: next.spoken,
        // What is in the film already doesn't need a file next to it.
        original: next.wanted.includes('original') && next.source.kind === 'sound',
        languages: next.wanted.filter((l) => l !== 'original'),
        again: !!next.again,
      };
      try {
        const saved = await backend.make(order, (step) => {
          if (step.kind === 'doing') update(path, { doing: step });
          if (step.kind === 'heard') update(path, (i) => ({ cues: [...i.cues, ...step.cues] }));
          if (step.kind === 'lines') update(path, { language: step.language, cues: step.cues });
          if (step.kind === 'written')
            update(path, (i) => ({ files: { ...i.files, [step.language]: step.path } }));
          if (step.kind === 'translated')
            update(path, (i) => {
              const texts = [...(i.texts[step.language] ?? [])];
              for (const [line, text] of step.texts) texts[line] = text;
              return { texts: { ...i.texts, [step.language]: texts } };
            });
        });
        update(path, (i) => ({
          state: 'done',
          doing: undefined,
          found: { ...i.found, saved },
          ...has(saved),
        }));
      } catch (why) {
        const stopped = why === STOPPED;
        update(path, (i) => ({
          state: stopped ? 'ready' : 'failed',
          doing: undefined,
          problem: stopped ? undefined : String(why),
          // Half-heard lines go. They come back at once when it goes on.
          ...(i.language ? {} : { cues: [] }),
        }));
        if (stopped)
          change((items) =>
            items.map((i) => (i.state === 'waiting' ? { ...i, state: 'ready' } : i)),
          );
      }
    }
    running.current = false;
    setBusy(false);
    setStopping(false);
  }, [change, update]);

  return useMemo(
    () => ({
      items,
      busy,
      stopping,
      add,
      update,
      /** `wanted` holds codes of languages, and "original" for what is said in the film. */
      start(paths: string[], wanted: string[]) {
        change((items) =>
          items.map((i) =>
            paths.includes(i.found.path) && i.state !== 'working'
              ? { ...i, state: 'waiting', wanted, old: false }
              : i,
          ),
        );
        void work();
      },
      /** Hears the film once more, and forgets what was made of it. */
      again(path: string) {
        update(path, (i) => ({
          state: 'waiting',
          again: true,
          old: false,
          wanted: ['original', ...Object.keys(i.texts)],
          language: null,
          cues: [],
          texts: {},
        }));
        void work();
      },
      stop() {
        setStopping(true);
        void backend.stop('film');
      },
      remove(path: string) {
        change((items) => items.filter((i) => i.found.path !== path));
      },
      forget(path: string) {
        void backend.forget(path);
        change((items) => items.filter((i) => i.found.path !== path));
      },
    }),
    [items, busy, stopping, add, update, change, work],
  );
}

export type Films = ReturnType<typeof useFilms>;
