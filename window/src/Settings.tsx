import { backend } from './backend';
import type { About, Settings } from './types';
import { size } from './words';

export function SettingsPage({
  about,
  busy,
  save,
}: {
  about: About;
  busy: boolean;
  save: (change: Partial<Settings>) => void;
}) {
  const { settings } = about;
  const choose = async (key: 'models' | 'subtitles', title: string) => {
    const path = await backend.chooseFolder(title);
    if (path) save({ [key]: path });
  };
  return (
    <main className="page">
      <h1>Settings</h1>
      <section className="setting">
        <h2>Where models are kept</h2>
        <p className="path">{about.folder}</p>
        <p>
          {about.space !== null && `${size(about.space)} is free there. `}
          Models are large. When you choose another folder, the ones you have move along.
        </p>
        <button disabled={busy} onClick={() => choose('models', 'Choose a folder for models')}>
          Choose another folder
        </button>
        {settings.models && (
          <button className="quiet" disabled={busy} onClick={() => save({ models: null })}>
            Back to the usual one
          </button>
        )}
      </section>
      <section className="setting">
        <h2>Where subtitles go</h2>
        <p className="path">{settings.subtitles ?? 'Next to the film'}</p>
        <p>
          Next to the film, under the same name, is where players look for them. A file that is
          there already is never replaced.
        </p>
        <button onClick={() => choose('subtitles', 'Choose a folder for subtitles')}>
          Choose a folder
        </button>
        {settings.subtitles && (
          <button className="quiet" onClick={() => save({ subtitles: null })}>
            Next to the film again
          </button>
        )}
      </section>
      <section className="setting">
        <h2>What leaves this computer</h2>
        <p>
          Nothing. Parrotfish goes online for one thing only: to download a model you asked for,
          from Hugging Face. It has no accounts, counts nothing, and doesn't look for updates.
        </p>
      </section>
      <section className="setting">
        <h2>About</h2>
        <p>
          Parrotfish {about.version}, from Sharkware. Free and open source under Apache 2.0. It
          stands on whisper.cpp, llama.cpp and ffmpeg. Their licenses are in the folder of the app.
        </p>
      </section>
    </main>
  );
}
