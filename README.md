# @endrikexe/template-matcher

TypeScript bindings for rustautogui template matching via N-API.

## Current Status

The repository now boots as a working napi-rs addon and exposes a working matcher API:

- `TemplateMatcher`
- `MatchMode`
- `prepareTemplateFromFile`
- `prepareTemplateFromBuffer`
- `storeTemplateFromFile`
- `findOnScreen`
- `findStoredOnScreen`
- `matchImageBuffers`
- `matchImageFiles`

On-screen searches are exposed through `TemplateMatcher`. Raw image-to-image matching is available through the top-level async helpers.

## Local Development

Requirements:

- Node.js 18.17+
- Rust stable
- npm

Linux build prerequisites:

- `libx11-dev`
- `libxtst-dev`

Install and build:

```bash
npm install
npm run build:debug
npm test
```

## Use In Another TypeScript Project Before Publishing

There are two practical ways to consume this package locally before publishing it to npm.

### Option 1: Use a package link during active development

Use this when you are changing this addon frequently and want the consuming project to see updates without reinstalling the package every time.

In this repository:

```bash
npm install
npm run build:debug
npm link
```

In your TypeScript project:

```bash
npm link @endrikexe/template-matcher
```

If your consuming project uses Bun, use Bun's link flow instead.

In this repository:

```bash
bun link
```

In the Bun project:

```bash
bun link @endrikexe/template-matcher
```

If you want Bun to save the dependency in `package.json`, use:

```bash
bun link @endrikexe/template-matcher --save
```

That will save this dependency form:

```json
{
  "dependencies": {
    "@endrikexe/template-matcher": "link:@endrikexe/template-matcher"
  }
}
```

Then import it normally:

```ts
import { TemplateMatcher, matchImageFiles } from '@endrikexe/template-matcher'
```

Notes:

- Re-run `npm run build:debug` here after native code changes.
- Because `npm link` symlinks the whole folder, the generated `.node` binary is available immediately after rebuilding.

### Option 2: Install from a local folder or tarball snapshot

Use this when you want your consuming project to depend on a fixed local build instead of a symlink.

Build this package first:

```bash
npm install
npm run build:debug
```

Then in the consuming project either install from the folder:

```bash
npm install ../template-matcher
```

If the consuming project uses Bun, install it like this instead:

```bash
bun add file:../template-matcher
```

or pack it and install the tarball:

```bash
npm pack
```

Then in the consuming project:

```bash
npm install ../template-matcher/endrikexe-template-matcher-1.0.0.tgz
```

With Bun, install the packed tarball like this:

```bash
bun add ../template-matcher/endrikexe-template-matcher-1.0.0.tgz
```

You can also pin it in `package.json` with a local file dependency:

```json
{
  "dependencies": {
    "@endrikexe/template-matcher": "file:../template-matcher"
  }
}
```

Notes:

- The package now includes `*.node` files in `package.json`, so local folder and tarball installs can carry the compiled native binding.
- If you rebuild this addon after installing it with `file:` or a tarball, reinstall it in the consuming project so the updated binary is copied over.
- Bun does not run dependency lifecycle scripts by default, which is fine here as long as you build this package before installing it into the Bun project.

### Recommended workflow

- Use `bun link` if the consuming project already uses Bun.
- Use `npm link` if both sides are already on npm and that is simpler for your setup.
- Use `npm pack` when you want to test the package as a real dependency snapshot.

### Consumer project requirements

- The consuming project does not need Rust just to run the already-built addon.
- The consuming project must use the same OS and architecture the `.node` binary was built for.
- If you install from source without a built `.node` file, imports will fail because there is no postinstall build step in this package.

## Target Platforms

The current package configuration targets:

- Windows x64
- Linux x64 (glibc)
- Linux arm64 (glibc)

## Examples

### On-screen match from a template file

```ts
import { MatchMode, TemplateMatcher } from '@endrikexe/template-matcher'

const matcher = new TemplateMatcher(false)

matcher.prepareTemplateFromFile('button.png', {
  matchMode: MatchMode.Segmented,
})

const matches = await matcher.findOnScreen(0.95)

if (matches?.length) {
  console.log('best match:', matches[0])
}
```

### On-screen match from an in-memory buffer

```ts
import { readFile } from 'node:fs/promises'
import { MatchMode, TemplateMatcher } from '@endrikexe/template-matcher'

const matcher = new TemplateMatcher(false)
const templateBuffer = await readFile('button.png')

matcher.prepareTemplateFromBuffer(templateBuffer, {
  matchMode: MatchMode.Fft,
  threshold: 0.7,
})

const matches = await matcher.findOnScreen(0.92)
console.log(matches)
```

### Store template aliases and search by name

```ts
import { MatchMode, TemplateMatcher } from '@endrikexe/template-matcher'

const matcher = new TemplateMatcher(false)

matcher.storeTemplateFromFile('submit', 'submit-button.png', {
  matchMode: MatchMode.Segmented,
})

matcher.storeTemplateFromFile('cancel', 'cancel-button.png', {
  matchMode: MatchMode.Segmented,
})

const submitMatches = await matcher.findStoredOnScreen('submit', 0.95)
const cancelMatches = await matcher.findStoredOnScreen('cancel', 0.95)

console.log({ submitMatches, cancelMatches })
```

### Restrict search to a screen region

```ts
import { MatchMode, TemplateMatcher } from '@endrikexe/template-matcher'

const matcher = new TemplateMatcher(false)

matcher.prepareTemplateFromFile('panel-icon.png', {
  matchMode: MatchMode.Segmented,
  region: {
    x: 100,
    y: 200,
    width: 640,
    height: 480,
  },
})

const matches = await matcher.findOnScreen(0.9)
console.log(matches)
```

### Match two encoded image buffers

```ts
import { readFile } from 'node:fs/promises'
import { MatchMode, matchImageBuffers } from '@endrikexe/template-matcher'

const sourceImage = await readFile('screenshot.png')
const templateImage = await readFile('button.png')

const matches = await matchImageBuffers(sourceImage, templateImage, 0.95, {
  matchMode: MatchMode.Segmented,
})

console.log(matches)
```

### Match two image files directly

```ts
import { MatchMode, matchImageFiles } from '@endrikexe/template-matcher'

const matches = await matchImageFiles('screenshot.png', 'button.png', 0.95, {
  matchMode: MatchMode.Fft,
})

console.log(matches)
```

### Validate arguments and handle failures

```ts
import { matchImageFiles } from '@endrikexe/template-matcher'

try {
  await matchImageFiles('source.png', 'template.png', 1.1)
} catch (error) {
  console.error('match failed:', error)
}
```

## API Notes

- `findOnScreen` returns `null` when no prepared template has been matched on screen.
- `findStoredOnScreen` returns `null` when the stored alias has no matches on screen.
- `matchImageBuffers` and `matchImageFiles` return an empty array when no image match meets the requested precision.
- `precision` and `threshold` must be between `0.0` and `1.0`.

## Notes

- Search calls are async and return Promises.
- Raw image matching is exercised by fixture-backed integration tests under `__test__/fixtures`.
- OpenCL support is intentionally out of scope for the first implementation slice.
- The repository still needs final publish metadata before release.
