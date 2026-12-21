<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# docs-site

The documentation site at <https://docs.opencash.nl>, built with VitePress: the Handleiding
(`handleiding/`, Dutch), the manual (`en/manual/`, English) and the technical pages that
`.vitepress/config.ts` publishes from the repository.

```sh
cd docs-site
npm ci
npm run dev     # a local preview
npm run build   # what .github/workflows/docs.yml runs
```

## Screenshots

The screenshots of the manual live in `public/screenshots/nl/` (Dutch UI, used by the Handleiding)
and `public/screenshots/en/` (English UI, used by the manual), as WebP at 1440 by 900 in the light
theme, with a `-telefoon` shot at 390 px for the pages about phone use. A page links one as
`/screenshots/<nl|en>/<name>.webp` with alt text in its own language.

`tests/e2e/manual-screenshots.spec.ts` makes all of them from synthetic data: the fixture pages,
and a vereniging the console command creates for the sign-in, invitation and Relaties screens.
From the repository root, regenerate them with:

```sh
scripts/dev/with-scratch-services.sh <scratch dir> -- npm run screenshots:manual
```

A new screen for the manual is one line in the `shots` list of that script, then a rerun. Check
the changed images before you commit them.

## Videos

Four instruction videos live in `public/videos/nl/` and `public/videos/en/`: WebM (VP9) at 1440 by
900 in the light theme, each with a WebVTT caption track `<name>.vtt` in its language, and no sound.
A page shows one in a `<video controls>` with its `<track kind="captions">`, above the steps that
describe the same task.

`tests/e2e/manual-videos.spec.ts` records them from the running app, each from a new synthetic
vereniging, and encodes them with the ffmpeg Playwright installs beside Chromium (or the one
`FFMPEG` names). Record them again for every release:

```sh
scripts/dev/with-scratch-services.sh <scratch dir> -- npm run videos:manual
```

A recording is never byte-identical, so CI checks only that every video has its track and that
the manual shows both (`scripts/checks/manual-videos.sh`). Watch the changed videos before you
commit them.
