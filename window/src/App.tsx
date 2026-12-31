import { useCallback, useEffect, useState } from 'react';
import fish from '../../brand/parrotfish.svg';
import { backend } from './backend';
import { Dock } from './Dock';
import { FilmPage } from './FilmPage';
import { FilmList } from './FilmList';
import { useFilms } from './films';
import { Models, useDownloads } from './Models';
import { SettingsPage } from './Settings';
import type { About, Settings } from './types';

type Page = 'films' | 'models' | 'settings';
const PAGES: [Page, string][] = [
  ['films', 'Films'],
  ['models', 'Models'],
  ['settings', 'Settings'],
];

export function App() {
  const [about, setAbout] = useState<About | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [page, setPage] = useState<Page>('films');
  const [open, setOpen] = useState<string | null>(null);
  const [over, setOver] = useState(false);
  const [looking, setLooking] = useState(false);
  const films = useFilms();

  const refresh = useCallback(
    () => backend.about().then(setAbout, (why) => setProblem(String(why))),
    [],
  );
  const downloads = useDownloads(refresh, setProblem);
  useEffect(() => void refresh(), [refresh]);

  const { add } = films;
  const bring = useCallback(
    async (paths: string[]) => {
      if (!paths.length) return;
      setPage('films');
      setOpen(null);
      setLooking(true);
      try {
        if (!(await add(paths))) setProblem('There are no films in this folder.');
      } catch (why) {
        setProblem(String(why));
      }
      setLooking(false);
    },
    [add],
  );
  useEffect(() => backend.onDrop(setOver, (paths) => void bring(paths)), [bring]);

  const save = useCallback(
    async (change: Partial<Settings>) => {
      if (!about) return;
      const settings = { ...about.settings, ...change };
      // At once, because pressing several quickly must not lose one.
      setAbout({ ...about, settings });
      try {
        await backend.saveSettings(settings);
      } catch (why) {
        setProblem(String(why));
      }
      await refresh();
    },
    [about, refresh],
  );

  if (!about)
    return problem ? (
      <p className="starting">{problem}</p>
    ) : (
      <p className="starting">Parrotfish is waking up</p>
    );

  const shown = films.items.find((i) => i.found.path === open);
  return (
    <div className="app">
      <header className="top">
        <img src={fish} alt="" />
        <strong>Parrotfish</strong>
        <nav>
          {PAGES.map(([id, name]) => (
            <button
              key={id}
              aria-current={page === id ? 'page' : undefined}
              onClick={() => (setPage(id), setOpen(null))}
            >
              {name}
            </button>
          ))}
        </nav>
        <span className="top-card" title="What the models run on">
          {about.card
            ? `${about.card.name}, ${Math.round(about.card.total / 2 ** 30)} GB`
            : 'No graphics card found, so the processor does the work'}
        </span>
      </header>

      {problem && (
        <div className="problem" role="alert">
          <p>{problem}</p>
          <button onClick={() => setProblem(null)}>Close</button>
        </div>
      )}

      {page === 'models' && (
        <Models
          about={about}
          downloads={downloads}
          busy={films.busy}
          save={save}
          refresh={refresh}
          onProblem={setProblem}
        />
      )}
      {page === 'settings' && <SettingsPage about={about} busy={films.busy} save={save} />}
      {page === 'films' &&
        (shown ? (
          <FilmPage
            key={open}
            item={shown}
            films={films}
            about={about}
            downloads={downloads}
            back={() => setOpen(null)}
            onProblem={setProblem}
          />
        ) : (
          <>
            <FilmList
              films={films}
              about={about}
              looking={looking}
              onOpen={setOpen}
              onAdd={bring}
            />
            {films.items.some((i) => !i.old) && (
              <Dock
                films={films}
                about={about}
                downloads={downloads}
                save={save}
                onProblem={setProblem}
              />
            )}
          </>
        ))}

      {over && (
        <div className="over">
          <p className="caption">Let go, and I'll listen.</p>
        </div>
      )}
    </div>
  );
}
