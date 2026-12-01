# Celer documentation

Astro and Fumapress build the MDX guides. The Notebook layout puts search,
the language switch and the GitHub link in the top bar.

Pages live in `content/<locale>/`. English is at `/en/`, Japanese at `/ja/`
and Simplified Chinese at `/zh-CN/`. The root redirects to English.
Each locale has its own navigation and search. Keep page slugs, example code
and the sidebar order in `meta.json` in sync across locales.

## Build and check

From the repository root, run the same Alpine-based checks as CI.

```sh
docker run --rm -v "$PWD:/project" -w /project/docs \
  -e DOCS_SITE_URL=https://nexryai.github.io \
  -e DOCS_BASE_PATH=/celer -e CI=true \
  node:24-alpine sh -ec '
    apk add --no-cache git
    git config --global --add safe.directory /project
    corepack enable
    corepack install --global pnpm@10.33.0
    pnpm install --frozen-lockfile --store-dir /tmp/pnpm-store
    pnpm types:check
    pnpm test
  '
```

The Pages workflow merges `docs/dist` with the signed package repositories.
The documentation and package indexes share the
[GitHub Pages site](https://nexryai.github.io/celer/).

## Publishing

In the GitHub repository, set **Settings → Pages → Source** to **GitHub
Actions** and configure the Actions secret `BINHOST_GPG_PRIVATE_KEY` with a
dedicated ASCII-armored RSA repository signing key. If it is passphrase-protected,
also set `BINHOST_GPG_PASSPHRASE`. Keep the same key across publications so
existing clients can continue to verify updates.

Push to `main`, or run **Publish documentation and package repositories** on
`main` with `publish` selected. Pull requests and manual runs with publishing
disabled build and verify the packages with a temporary key. Increase the
version in `Cargo.toml` and update `Cargo.lock` for releases that package
managers should install as upgrades.
