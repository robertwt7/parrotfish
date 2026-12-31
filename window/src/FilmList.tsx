import fish from '../../brand/parrotfish.svg';
import { backend } from './backend';
import { FilmMap, type Row } from './FilmMap';
import { film, type Films, type Item } from './films';
import { Picture } from './Picture';
import type { About } from './types';
import { doing, list, long, nameOf, soundName, subtitlesName } from './words';

export function FilmList({
  films,
  about,
  looking,
  onOpen,
  onAdd,
}: {
  films: Films;
  about: About;
  looking: boolean;
  onOpen: (path: string) => void;
  onAdd: (paths: string[]) => void;
}) {
  const now = films.items.filter((i) => !i.old);
  const before = films.items.filter((i) => i.old);
  const files = async () => onAdd(await backend.chooseFiles());
  const folder = async () => {
    const path = await backend.chooseFolder('Choose a folder with films');
    if (path) onAdd([path]);
  };
  const buttons = (
    <div className="choose">
      <button className={now.length ? undefined : 'main'} onClick={files}>
        {now.length ? 'Add films' : 'Choose films'}
      </button>
      <button onClick={folder}>{now.length ? 'Add a folder' : 'Choose a folder'}</button>
    </div>
  );
  return (
    <main className="list">
      {now.length ? (
        <>
          {now.map((item) => (
            <Card key={item.found.path} item={item} films={films} about={about} onOpen={onOpen} />
          ))}
          {buttons}
        </>
      ) : (
        <section className="empty">
          <div className="screen">
            <img className="empty-fish" src={fish} alt="" />
            <p className="caption">
              Drop your films here.
              <br />
              I'll write down what they say.
            </p>
          </div>
          {buttons}
          <p className="empty-note">
            An .srt file works too, if you only want it translated. Everything happens on this
            computer, and your films are only read.
          </p>
        </section>
      )}
      {looking && <p className="looking">Looking into the files</p>}
      {before.length > 0 && (
        <section className="before">
          <h2>Done before</h2>
          {before.map((item) => (
            <Card key={item.found.path} item={item} films={films} about={about} onOpen={onOpen} />
          ))}
        </section>
      )}
    </main>
  );
}

function Card({
  item,
  films,
  about,
  onOpen,
}: {
  item: Item;
  films: Films;
  about: About;
  onOpen: (path: string) => void;
}) {
  const { found, state } = item;
  const { languages } = about;
  const it = film(item);
  const open = item.cues.length > 0;
  const first = item.cues.find((c) => c.end - c.start > 1500) ?? item.cues[0];
  const made = Object.keys(item.files);

  let status = '';
  if (state === 'waiting') status = 'Waiting for its turn';
  if (state === 'working') status = films.stopping ? 'Stopping' : doing(languages, item);
  if (state === 'done')
    status = made.length ? `Subtitles in ${list(made.map((l) => nameOf(languages, l)))}` : 'Done';

  return (
    <article className="card" data-state={state}>
      <button
        className="card-picture"
        disabled={!open}
        onClick={() => onOpen(found.path)}
        aria-label={`Open ${found.name}`}
      >
        <Picture
          film={it.picture ? found.path : null}
          at={first ? (first.start + first.end) / 2 : it.length * 0.3}
          width={320}
        >
          {first && (
            <span className="caption" dir="auto">
              {first.text}
            </span>
          )}
        </Picture>
      </button>
      <div className="card-body">
        <h3>
          {open ? <button onClick={() => onOpen(found.path)}>{found.name}</button> : found.name}
          {it.length > 0 && <small>{long(it.length)}</small>}
        </h3>
        {item.problem && <p className="card-problem">{item.problem}</p>}
        {open || state === 'working' ? (
          <FilmMap
            length={it.length}
            cues={item.cues}
            rows={rows(item, about)}
            heard={heard(item)}
          />
        ) : (
          found.film && state !== 'waiting' && <Choices item={item} films={films} about={about} />
        )}
        {status && (
          <p className="card-status" role="status">
            {status}
          </p>
        )}
      </div>
      <div className="card-do">
        {open && (
          <button onClick={() => onOpen(found.path)}>{state === 'done' ? 'Open' : 'Watch'}</button>
        )}
        {state === 'done' && item.old && (
          <button
            className="quiet"
            onClick={() => films.forget(found.path)}
            title="The subtitle files stay where they are"
          >
            Take off the list
          </button>
        )}
        {(state === 'ready' || state === 'failed' || (state === 'done' && !item.old)) && (
          <button className="quiet" onClick={() => films.remove(found.path)}>
            Take off the list
          </button>
        )}
      </div>
    </article>
  );
}

const heard = (item: Item) =>
  item.state === 'working' && item.doing?.stage === 'listening' ? item.doing.done : undefined;

export function rows(item: Item, about: About): Row[] {
  const name = (code: string) => nameOf(about.languages, code);
  const wanted = item.state === 'working' || item.state === 'waiting' ? item.wanted : [];
  const others = new Set([
    ...Object.keys(item.texts),
    ...wanted.filter((l) => l !== 'original' && l !== item.language),
  ]);
  return [
    { code: 'original', name: item.language ? name(item.language) : 'As spoken' },
    ...[...others].map((code) => ({ code, name: name(code), texts: item.texts[code] ?? [] })),
  ];
}

/** Where the lines come from, and in which language they are. */
function Choices({ item, films, about }: { item: Item; films: Films; about: About }) {
  const it = film(item);
  const speech = about.models.find((m) => m.job === 'speech' && m.chosen);
  const hears = about.languages.filter((l) =>
    speech?.family === 'parakeet' ? l.parakeet : l.whisper,
  );
  const track = it.sounds.find((s) => s.track === item.source.track);
  if (item.found.subtitles_only) return <p className="card-status">Only to translate</p>;
  return (
    <div className="card-choices">
      <select
        aria-label="Where the lines come from"
        value={`${item.source.kind} ${item.source.track}`}
        onChange={(e) => {
          const [kind, number] = e.target.value.split(' ');
          films.update(item.found.path, {
            source: { kind: kind as 'sound', track: Number(number) },
            spoken: null,
          });
        }}
      >
        {it.subtitles.map((s) => (
          <option key={s.track} value={`subtitles ${s.track}`} disabled={!s.text}>
            {subtitlesName(about.languages, it, s)}
          </option>
        ))}
        {it.sounds.map((s) => (
          <option key={s.track} value={`sound ${s.track}`}>
            {soundName(about.languages, it, s)}
          </option>
        ))}
      </select>
      {item.source.kind === 'sound' && (
        <select
          aria-label="Which language is spoken"
          value={item.spoken ?? ''}
          onChange={(e) => films.update(item.found.path, { spoken: e.target.value || null })}
        >
          <option value="">
            Find out the language
            {track?.language ? ` (the file says ${nameOf(about.languages, track.language)})` : ''}
          </option>
          {hears.map((l) => (
            <option key={l.code} value={l.code}>
              They speak {l.name}
            </option>
          ))}
        </select>
      )}
    </div>
  );
}
