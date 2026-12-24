# The compliance packages

The compliance pages are also two npm packages, so another front end
can render them in its own look:

- `@crumbkit/compliance-headless` parses a `compliance-site/compliance/v4`
  document, the `compliance.json` that `compliance-site build --out`
  writes, and returns each page's headlines, tiles, rows, counts and words.
  It has no DOM, network or styling, and reads the document only through a
  `ComplianceSource` that the app passes in.
- `@crumbkit/compliance-react` holds the React hooks over it, such as
  `useComplianceDocument` and `useCompliance`. They keep each page's filters
  in the page address and return prop getters, and render nothing.

Both ship compiled JavaScript and declarations, depend on `@crumbkit/ui` by
exact version, and come from npmjs. The core also depends on
`@crumbkit/web`, for zod set up to run without `new Function`, by exact
version. The React package needs React 19.

No release publishes them yet. A release publishes them only once the
repository variable `NPM_PUBLISH` is `true`, which the owner sets after npmjs
holds `@crumbkit/ui` and `@crumbkit/web` at the versions `ui/` pins and each package has this
repository's release workflow as its trusted publisher. Until then a release
attaches the binary archives alone.

## Install

```sh
pnpm add @crumbkit/compliance-headless@<version> @crumbkit/compliance-react@<version>
```

`<version>` is a compliance-site release, such as `0.1.0`; both packages carry the
release's version. The install needs no build step, no override and no change
to pnpm's settings. A project that sets `minimumReleaseAge` installs a
release once it is that old.

The app supplies the source and the address:

```ts
import { readDocument, type ComplianceSource } from "@crumbkit/compliance-headless/source";
import { useCompliance } from "@crumbkit/compliance-react/useCompliance";

const source: ComplianceSource = {
  read: async () => (await fetch("/compliance.json")).json(),
};
```

`scripts/check-packages/consumer.ts` is a whole example: it reads the sample
document, renders the Compliance page's headline and counts under
`react-dom/server`, and is what the release checks.

## Verify a download

Each GitHub release carries a build provenance attestation for every file it
attaches. A release that publishes the packages also attaches the two
tarballs beside the binary archives and lists them in `SHA256SUMS`. To check that a file was built by compliance-site's release workflow
from this repository:

```sh
gh attestation verify crumbkit-compliance-headless-<version>.tgz \
  --repo crumbkit/compliance-site \
  --signer-workflow crumbkit/compliance-site/.github/workflows/release.yml
```

The same command checks a binary archive. npmjs shows the provenance of each
version it got from the workflow, and `npm audit signatures` checks it.

## How a release builds them

The committed manifests in `ui/headless` and `ui/react` stay at `0.0.0`,
point their exports at `src/`, and name `@crumbkit/ui` and `@crumbkit/web`
by their git tags, so the
page and the tests use the source with no build. The `packages` job of
`.github/workflows/release.yml` runs:

1. `scripts/pack-packages/pack.sh <version> <dir>`, which builds each
   package's `dist/` with `tsc -p tsconfig.build.json`, sets both versions,
   names `@crumbkit/ui` and `@crumbkit/web` by the exact versions their
   tags' `package.json` files hold, and packs. For a release that publishes,
   it stops unless npmjs holds each version with the same `dist/` as its tag;
   any other run only warns.
2. `scripts/check-packages/check.sh <version> <dir>`, which installs both
   tarballs into a new project with pnpm's default settings, from a local
   registry that also serves the tags' `@crumbkit/ui` and `@crumbkit/web`,
   checks that one copy of each is installed, type-checks `consumer.ts` and compares
   its render with `expected.html`.

The `release` job attests the binary archives and `SHA256SUMS` and attaches
them, without waiting for the packages. When `NPM_PUBLISH` is `true` and the
run is on main or a `v*` tag, the `publish` job then adds the tarballs to
`SHA256SUMS`, attests them, publishes the core and then the hooks to npmjs
with npm trusted publishing, which uses no stored token, and attaches the
tarballs to the release. A run again skips a version npmjs already holds.

Both scripts run locally after `pnpm install --frozen-lockfile` in `ui/`.
