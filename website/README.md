# Koeji website

Use Node.js 24 and run these commands from `website/`.

```sh
npm ci
npm run dev
```

Run `npm test` and `npm run build` before publishing. Use `npm run preview` to check the production build locally.

## GitHub Pages

Set **Settings → Pages → Source** to **GitHub Actions** once. Pushes to `main` that change `website/`, `crates/ui/icon.svg` or [the deployment workflow](../.github/workflows/pages.yml) test, build and publish `website/dist/` to [Koeji](https://pranab-kr.github.io/koeji/).

To redeploy manually, run `gh workflow run pages.yml --ref main`. Check the latest run and the published URL with the GitHub CLI.

```sh
gh run list --workflow pages.yml --limit 1
gh api repos/Pranab-kr/koeji/pages --jq '{status, html_url}'
```

## Downloads and demos

The links in `src/platform.ts` are pinned to the published release. When publishing a new version, check the asset names with `gh release view --json tagName,assets` and update the version and Arch package revision there. The site runs without an API token.

The six-second audio demo plays a generated voice sample and shows a scripted cleanup. The email demo also uses a scripted transcript. Neither demo requests the microphone or runs an inference model in the browser.
