# Security

Report a problem in private, with "Report a vulnerability" under the Security tab of this repository. Please don't open an issue for it.

## What leaves your computer

Nothing about you or your films. Parrotfish goes online for one thing: to download a model you asked for, from huggingface.co. There is no account, no counting and no search for updates.

- **Models** come at a fixed version, and are checked against a SHA-256 that is part of the app. A file that doesn't match is thrown away.
- **ffmpeg** is built without any network support.
- **The translator** is a server on your own computer, because that is how llama.cpp works. It listens only to this computer, on a new port each time, and answers only with a key that is new each time. Web pages can't use it.
- **The window** can't load anything from the internet, and can only ask for the functions in `app/src/main.rs`.

## What to know

- **The app isn't signed** by a company that Windows or Apple knows, because that costs money every year. So both warn you the first time. `SHA256SUMS` next to every release says what the files should be.
- **Films are read by ffmpeg**, which is large and written in C. A film made to attack it could run a program as you. Be as careful with films from strangers as with any other file.
- **What was heard is kept** in the folder of the app, so that you can add a language later. "Take off the list" under "Done before" deletes it. The subtitle files stay.

## Versions

Fixes go into the newest version. There is no support for older ones.
