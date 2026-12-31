import { useState } from 'react';
import { type Films, type Item } from './films';
import { AddLanguage } from './Languages';
import type { Downloads } from './Models';
import type { About, Model, Settings } from './types';
import { list, nameOf, size } from './words';

/** The models that are needed for these films and aren't here yet. */
export function missing(about: About, items: Pick<Item, 'source' | 'cues'>[], wanted: string[]) {
  const chosen = (job: Model['job']) => about.models.find((m) => m.job === job && m.chosen);
  const needed = [
    items.some((i) => i.source.kind === 'sound' && !i.cues.length) && chosen('speech'),
    wanted.some((l) => l !== 'original') && chosen('translation'),
  ];
  return needed.filter((m): m is Model => !!m && !m.here);
}

/** The bar at the bottom: which languages, and go. */
export function Dock({
  films,
  about,
  downloads,
  save,
  onProblem,
}: {
  films: Films;
  about: About;
  downloads: Downloads;
  save: (change: Partial<Settings>) => void;
  onProblem: (why: string) => void;
}) {
  const [fetching, setFetching] = useState(false);
  const { settings, languages } = about;
  const original = settings.original ?? true;
  const wanted = [...(original ? ['original'] : []), ...settings.languages];
  const todo = films.items.filter(
    (i) => !i.old && i.found.film && (i.state === 'ready' || i.state === 'failed'),
  );
  const waiting = films.items.filter((i) => i.state === 'waiting').length;
  const needed = missing(about, todo, wanted);
  const room = needed.reduce((sum, m) => sum + m.size, 0);
  const translates = languages.filter((l) => l.translate);
  const coming = needed
    .map((m) => ({ model: m, bytes: downloads.now[m.id] }))
    .find((d) => d.bytes !== undefined);

  const go = async () => {
    const paths = todo.map((i) => i.found.path);
    setFetching(true);
    try {
      for (const model of needed) if (!(await downloads.start(model))) return;
      films.start(paths, wanted);
    } catch (why) {
      onProblem(String(why));
    } finally {
      setFetching(false);
    }
  };

  return (
    <footer className="dock">
      <div className="dock-languages">
        <span>Subtitles in</span>
        <label className="chip">
          <input
            type="checkbox"
            checked={original}
            onChange={(e) => save({ original: e.target.checked })}
          />
          the language they speak
        </label>
        {settings.languages.map((code) => (
          <button
            key={code}
            className="chip"
            aria-label={`Leave out ${nameOf(languages, code)}`}
            onClick={() => save({ languages: settings.languages.filter((l) => l !== code) })}
          >
            {nameOf(languages, code)} <span aria-hidden>×</span>
          </button>
        ))}
        <AddLanguage
          languages={translates}
          without={settings.languages}
          label="Add a language"
          onPick={(code) => save({ languages: [...settings.languages, code] })}
        />
      </div>
      <div className="dock-go">
        {films.busy && waiting > 0 && (
          <p>{waiting === 1 ? 'One more film is waiting' : `${waiting} more films are waiting`}</p>
        )}
        {!fetching && !films.busy && needed.length > 0 && todo.length > 0 && wanted.length > 0 && (
          <p>
            First downloads {list(needed.map((m) => `${m.name} (${size(m.size)})`))}, once, into{' '}
            {about.folder}.
            {about.space !== null && about.space < room + 5e8 && (
              <strong>
                {' '}
                Only {size(about.space)} is free there. Choose another folder in Settings.
              </strong>
            )}
          </p>
        )}
        {fetching && coming && (
          <p role="status">
            Downloading {coming.model.name}: {size(coming.bytes!)} of {size(coming.model.size)}
            <progress max={coming.model.size} value={coming.bytes} />
          </p>
        )}
        {films.busy ? (
          <button className="main" disabled={films.stopping} onClick={films.stop}>
            {films.stopping ? 'Stopping' : 'Stop'}
          </button>
        ) : fetching ? (
          <button className="main" onClick={() => needed.forEach((m) => downloads.stop(m.id))}>
            Stop the download
          </button>
        ) : (
          <button className="main" disabled={!todo.length || !wanted.length} onClick={go}>
            {needed.length && todo.length ? 'Download and make subtitles' : 'Make subtitles'}
            {todo.length > 1 && ` for ${todo.length} films`}
          </button>
        )}
      </div>
    </footer>
  );
}
