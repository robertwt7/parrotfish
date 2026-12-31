import { memo, useCallback, useEffect, useRef, useState } from 'react';
import { backend } from './backend';
import { missing } from './Dock';
import { FilmMap } from './FilmMap';
import { film, type Films, type Item } from './films';
import { rows } from './FilmList';
import { AddLanguage } from './Languages';
import type { Downloads } from './Models';
import { Picture } from './Picture';
import type { About, Cue } from './types';
import { STOPPED } from './types';
import { doing, file, list, nameOf, size, time } from './words';

export function FilmPage({
  item,
  films,
  about,
  downloads,
  back,
  onProblem,
}: {
  item: Item;
  films: Films;
  about: About;
  downloads: Downloads;
  back: () => void;
  onProblem: (why: string) => void;
}) {
  const { found, cues, state } = item;
  const it = film(item);
  const all = rows(item, about);
  const others = all.slice(1);
  const [chosen, setChosen] = useState<string | null>(null);
  const [at, setAt] = useState(() =>
    Math.max(
      0,
      cues.findIndex((c) => c.end - c.start > 1500),
    ),
  );
  const [packing, setPacking] = useState<number | null>(null);
  const [copy, setCopy] = useState<string | null>(null);
  const playing = useRef<HTMLAudioElement | null>(null);
  const lines = useRef<HTMLDivElement>(null);

  const other = others.find((r) => r.code === chosen) ?? others[0];
  const texts = other?.texts;
  const cue = cues[at];
  const busy = state === 'working' || state === 'waiting';
  const files = Object.entries(item.files);
  const track =
    item.source.kind === 'sound'
      ? item.source.track
      : (it.sounds.find((s) => s.main) ?? it.sounds[0])?.track;

  const hush = () => {
    if (playing.current) URL.revokeObjectURL(playing.current.src);
    playing.current?.pause();
    playing.current = null;
  };
  useEffect(() => hush, []);

  const play = async (cue: Cue) => {
    if (track === undefined) return;
    hush();
    try {
      const audio = new Audio(
        URL.createObjectURL(await backend.clip(found.path, track, cue.start - 200, cue.end + 300)),
      );
      playing.current = audio;
      await audio.play();
    } catch (why) {
      if (playing.current) onProblem(String(why));
    }
  };

  const go = (line: number, scroll = true) => {
    const next = Math.min(Math.max(line, 0), cues.length - 1);
    setAt(next);
    if (scroll) lines.current?.children[next]?.scrollIntoView({ block: 'nearest' });
  };

  const { update } = films;
  const edit = useCallback(
    async (language: string, line: number, text: string) => {
      try {
        const saved = await backend.edit(found.path, language, line, text);
        update(found.path, {
          cues: saved.cues,
          texts: { ...saved.translations },
          files: Object.fromEntries(Object.entries(saved.files).map(([l, f]) => [l, f.path])),
        });
      } catch (why) {
        onProblem(String(why));
      }
    },
    [found.path, update, onProblem],
  );

  const add = async (code: string) => {
    for (const model of missing(about, [item], [code])) {
      const sure = await backend.sure(
        `Translating needs ${model.name}. Download it now? It is ${size(model.size)}.`,
        'Download',
      );
      if (!sure || !(await downloads.start(model))) return;
    }
    setChosen(code);
    films.start(
      [found.path],
      [
        ...files.map(([l]) => (l === item.language ? 'original' : l)),
        ...Object.keys(item.texts),
        code,
      ].filter((l, i, a) => a.indexOf(l) === i),
    );
  };

  const pack = async () => {
    setPacking(0);
    try {
      setCopy(await backend.pack(found.path, setPacking));
    } catch (why) {
      if (why !== STOPPED) onProblem(String(why));
    }
    setPacking(null);
  };

  const again = async () => {
    const model = about.models.find((m) => m.job === 'speech' && m.chosen);
    if (!model?.here)
      return onProblem(`Download ${model?.name ?? 'a model that listens'} first, under Models.`);
    if (
      await backend.sure(
        `Listen to the whole film again with ${model.name}? The lines here are replaced, with whatever you changed in them.`,
        'Listen again',
      )
    )
      films.again(found.path);
  };

  return (
    <main
      className="film"
      onKeyDown={(e) => {
        if ((e.target as HTMLElement).closest('textarea, input, select')) return;
        if (e.key === 'ArrowDown') go(at + 1);
        else if (e.key === 'ArrowUp') go(at - 1);
        else if (e.key === ' ' && cue && !(e.target as HTMLElement).closest('.film-side'))
          void play(cue);
        else return;
        e.preventDefault();
      }}
    >
      <header className="film-top">
        <button onClick={back}>Back</button>
        <h1>{found.name}</h1>
        {busy && (
          <p role="status">
            {films.stopping
              ? 'Stopping'
              : state === 'waiting'
                ? 'Waiting for its turn'
                : doing(about.languages, item)}
            <button disabled={films.stopping} onClick={films.stop}>
              Stop
            </button>
          </p>
        )}
        {item.problem && <p className="card-problem">{item.problem}</p>}
      </header>

      <FilmMap
        length={it.length}
        cues={cues}
        rows={all}
        at={cue?.start}
        heard={
          state === 'working' && item.doing?.stage === 'listening' ? item.doing.done : undefined
        }
        onPick={(ms) => {
          const line = cues.findIndex((c) => c.end >= ms);
          go(line < 0 ? cues.length - 1 : line);
        }}
      />

      <div className="film-columns">
        <aside className="film-side">
          <Picture
            film={it.picture ? found.path : null}
            at={cue ? (cue.start + cue.end) / 2 : 0}
            width={640}
          >
            {cue && (
              <p className="caption" dir="auto">
                {texts?.[at] ?? cue.text}
              </p>
            )}
          </Picture>
          {cue && track !== undefined && (
            <div className="film-play">
              <button onClick={() => void play(cue)}>Hear this line</button>
              <span>
                {time(cue.start)} to {time(cue.end)}
              </span>
            </div>
          )}
          {!busy && (
            <section className="film-more">
              <AddLanguage
                languages={about.languages.filter((l) => l.translate)}
                without={[...Object.keys(item.texts), item.language ?? '']}
                label="Add a language"
                onPick={(code) => void add(code)}
              />
              {it.picture && files.length > 0 && (
                <button
                  disabled={packing !== null}
                  onClick={pack}
                  title="Picture and sound stay as they are. Handy for a TV or a phone."
                >
                  {packing === null
                    ? 'Make a copy of the film with these inside'
                    : `Copying the film ${Math.floor(packing * 100)}%`}
                </button>
              )}
              {packing !== null && (
                <button onClick={() => void backend.stop('pack')}>Stop copying</button>
              )}
              {copy && (
                <p>
                  Made{' '}
                  <button className="link" onClick={() => void backend.show(copy)}>
                    {file(copy)}
                  </button>
                </p>
              )}
              {item.source.kind === 'sound' && (
                <button className="quiet" onClick={again}>
                  Listen again
                </button>
              )}
              {Object.keys(downloads.now).length > 0 && (
                <p role="status">
                  Downloading{' '}
                  {list(
                    about.models
                      .filter((m) => m.id in downloads.now)
                      .map((m) => `${m.name}, ${size(downloads.now[m.id]!)} of ${size(m.size)}`),
                  )}
                </p>
              )}
            </section>
          )}
          {files.length > 0 && (
            <section>
              <h2>Show the file</h2>
              <ul className="files">
                {files.map(([language, path]) => (
                  <li key={language}>
                    <button
                      className="link"
                      title={path}
                      onClick={() => backend.show(path).catch((why) => onProblem(String(why)))}
                    >
                      {nameOf(about.languages, language)}
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </aside>

        <section className="lines-box">
          <header className="lines-top">
            <span>{all[0]?.name}</span>
            {others.length > 1 ? (
              <select
                aria-label="Which translation to show"
                value={other?.code}
                onChange={(e) => setChosen(e.target.value)}
              >
                {others.map((r) => (
                  <option key={r.code} value={r.code}>
                    {r.name}
                  </option>
                ))}
              </select>
            ) : (
              <span>{other?.name}</span>
            )}
          </header>
          <div className="lines" ref={lines} data-two={!!other}>
            {cues.map((c, i) => (
              <Line
                key={i}
                line={i}
                cue={c}
                text={texts?.[i]}
                here={i === at}
                language={busy ? null : item.language}
                other={other?.code}
                onGo={go}
                onEdit={edit}
              />
            ))}
          </div>
          <p className="lines-note">
            {busy
              ? 'You can correct lines when it is done.'
              : 'Click a line to correct it. The file changes with it.'}
          </p>
        </section>
      </div>
    </main>
  );
}

const Line = memo(
  function Line({
    line,
    cue,
    text,
    here,
    language,
    other,
    onGo,
    onEdit,
  }: {
    line: number;
    cue: Cue;
    text?: string;
    here: boolean;
    /** Null while lines can't be changed. */
    language: string | null;
    other?: string;
    onGo: (line: number, scroll?: boolean) => void;
    onEdit: (language: string, line: number, text: string) => void;
  }) {
    return (
      <div className="line" data-here={here} onClick={() => onGo(line, false)}>
        <button className="line-time" aria-label={`Go to ${time(cue.start)}`}>
          {time(cue.start)}
        </button>
        <Text text={cue.text} onSave={language ? (t) => onEdit(language, line, t) : undefined} />
        {other && (
          <Text
            text={text ?? ''}
            onSave={language && text !== undefined ? (t) => onEdit(other, line, t) : undefined}
          />
        )}
      </div>
    );
  },
  (a, b) =>
    a.cue === b.cue &&
    a.text === b.text &&
    a.here === b.here &&
    a.language === b.language &&
    a.other === b.other &&
    a.onEdit === b.onEdit,
);

function Text({ text, onSave }: { text: string; onSave?: (text: string) => void }) {
  const [editing, setEditing] = useState(false);
  if (!editing || !onSave)
    return (
      <p
        dir="auto"
        className="line-text"
        data-edit={!!onSave}
        tabIndex={onSave ? 0 : undefined}
        onClick={() => setEditing(true)}
        onKeyDown={(e) => e.key === 'Enter' && (e.preventDefault(), setEditing(true))}
      >
        {text}
      </p>
    );
  const save = (now: string) => {
    setEditing(false);
    if (now.trim() && now.trim() !== text) onSave(now);
  };
  return (
    <textarea
      dir="auto"
      autoFocus
      rows={2}
      defaultValue={text}
      onBlur={(e) => save(e.target.value)}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key === 'Enter') (e.preventDefault(), e.currentTarget.blur());
        if (e.key === 'Escape') ((e.currentTarget.value = text), setEditing(false));
      }}
    />
  );
}
