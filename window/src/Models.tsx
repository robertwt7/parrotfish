import { useCallback, useMemo, useState } from 'react';
import { backend } from './backend';
import type { About, Model, Settings } from './types';
import { STOPPED } from './types';
import { size } from './words';

/** The downloads that are going on: how many bytes are there, by model. */
export function useDownloads(refresh: () => Promise<void>, onProblem: (why: string) => void) {
  const [now, setNow] = useState<Record<string, number>>({});
  const start = useCallback(
    async (model: Model) => {
      setNow((all) => ({ ...all, [model.id]: 0 }));
      try {
        await backend.download(model.id, (bytes) =>
          setNow((all) => ({ ...all, [model.id]: bytes })),
        );
        return true;
      } catch (why) {
        if (why !== STOPPED) onProblem(String(why));
        return false;
      } finally {
        setNow(({ [model.id]: _, ...others }) => others);
        await refresh();
      }
    },
    [refresh, onProblem],
  );
  return useMemo(() => ({ now, start, stop: (id: string) => void backend.stop(id) }), [now, start]);
}

export type Downloads = ReturnType<typeof useDownloads>;

export function Models({
  about,
  downloads,
  busy,
  save,
  refresh,
  onProblem,
}: {
  about: About;
  downloads: Downloads;
  busy: boolean;
  save: (change: Partial<Settings>) => void;
  refresh: () => Promise<void>;
  onProblem: (why: string) => void;
}) {
  const group = (job: Model['job'], title: string, words: string) => (
    <section className="models">
      <h2>{title}</h2>
      <p>{words}</p>
      {about.models
        .filter((m) => m.job === job)
        .map((model) => (
          <Row
            key={model.id}
            model={model}
            about={about}
            bytes={downloads.now[model.id]}
            busy={busy}
            onUse={() => save(job === 'speech' ? { speech: model.id } : { translation: model.id })}
            onDownload={() => void downloads.start(model)}
            onStop={() => downloads.stop(model.id)}
            onRemove={async () => {
              if (
                await backend.sure(
                  `Remove ${model.name} from this computer? You can download it again.`,
                  'Remove',
                )
              )
                await backend.remove(model.id).catch((why) => onProblem(String(why)));
              await refresh();
            }}
          />
        ))}
    </section>
  );
  return (
    <main className="page">
      <h1>Models</h1>
      <p className="page-lead">
        A model is a file that does the hard part. You need one that listens and, for other
        languages, one that translates. The bars show how much of
        {about.card ? ' your graphics card’s' : ' a graphics card’s'} memory each takes.
      </p>
      {group('speech', 'Listening', 'Hears what is said and writes it down.')}
      {group('translation', 'Translating', 'Puts it into another language.')}
    </main>
  );
}

function verdict(model: Model, about: About) {
  if (model.fit === 'no') return 'Too large for this computer';
  if (model.fit === 'slow')
    return about.card
      ? 'Works here, but slowly: only part of it fits on your graphics card'
      : 'Works here, but slowly, without a graphics card';
  return `Runs on your ${about.card?.name ?? 'graphics card'}`;
}

function Row({
  model,
  about,
  bytes,
  busy,
  onUse,
  onDownload,
  onStop,
  onRemove,
}: {
  model: Model;
  about: About;
  bytes?: number;
  busy: boolean;
  onUse: () => void;
  onDownload: () => void;
  onStop: () => void;
  onRemove: () => void;
}) {
  // Without a card of its own, next to one of the size it asks for.
  const whole = about.card ? about.card.total / 2 ** 20 : model.card * 1024;
  const part = Math.min(1, model.memory / whole);
  return (
    <article className="model" data-chosen={model.chosen}>
      <label>
        <input
          type="radio"
          name={model.job}
          checked={model.chosen}
          disabled={model.fit === 'no' || busy}
          onChange={onUse}
        />
        <span className="model-name">{model.name}</span>
        <span className="model-maker">
          from {model.maker}
          {model.recommended && <b>Best for this computer</b>}
        </span>
      </label>
      <p className="model-about">
        {model.about}{' '}
        <button className="link" onClick={() => void backend.page(model.id)}>
          Its page
        </button>
      </p>
      <div className="model-need" data-fit={model.fit}>
        <p>
          Needs a graphics card with <b>{model.card} GB</b>
        </p>
        <div className="gauge" aria-hidden>
          <i style={{ width: `${part * 100}%` }} />
        </div>
        <p>{verdict(model, about)}</p>
      </div>
      <div className="model-do">
        {bytes !== undefined ? (
          <>
            <progress max={model.size} value={bytes} />
            <span role="status">
              {size(bytes)} of {size(model.size)}
            </span>
            <button onClick={onStop}>Stop</button>
          </>
        ) : model.here ? (
          <>
            <span>Downloaded, {size(model.size)}</span>
            <button className="quiet" disabled={busy} onClick={onRemove}>
              Remove
            </button>
          </>
        ) : (
          <button disabled={model.fit === 'no'} onClick={onDownload}>
            Download {size(model.size)}
          </button>
        )}
      </div>
    </article>
  );
}
