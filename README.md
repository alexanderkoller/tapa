# Tapa

**Typst API Publishing Assistant**

Tapa publishes ordinary Typst manuals with Tidy references. The
Typst package generates the HTML pages and links. One Rust binary embeds
Typst 0.15.1, verifies examples, compiles PDFs, optimizes SVGs and
includes a browser playground. It can also serve the site on localhost.
No Node, Python or external Typst executable is needed for the Rust build.

**Try it!** is enabled by default for runnable examples. Before publishing,
review the local files your examples read. Tapa includes them in the
site so readers can run the examples. Use `--no-playground` to keep static
previews and example checks without bundling the editor or its dependencies.

## Tapa manual

Run `cargo run --locked -- watch` from this checkout to read
[Tapa’s own manual](manual.typ) and try the examples. To generate the
site and PDF in `dist/tapa/dev/`, run
`cargo run --locked -- build manual.typ --out dist/tapa`.

The [published manual](https://alexanderkoller.github.io/tapa/) is rebuilt
on each push to `main`. The [Pages workflow](.github/workflows/documentation.yml)
publishes all of `dist/tapa/` so the guide, API pages, PDF and playground
share the same assets. A failed build leaves the previous site online.

To enable deployment, open **Settings → Pages** and select **GitHub Actions**
as the source under **Build and deployment**. To publish without a new push,
open **Actions → Publish Tapa manual → Run workflow** and select `main`.

## Local installation

With Rust and Cargo installed, run this from the checkout on macOS or Linux.

```sh
./install.sh
```

The installer builds the CLI with Cargo, links the [Typst package](package/)
into your user package directory and verifies the installation by building
a small website and PDF. It prints the import for the version in
`package/typst.toml`, currently `#import "@local/tapa:0.1.0": manual`.

Keep the checkout in place. Changes under `package/` are available on the
next build. Rerun the installer after changing Rust code, embedded files
under `runtime/`, the package version or the location of the checkout.
It updates an existing symlink and refuses to replace a regular file or
directory. Other package versions are left alone.

For a CLI-only install, use `cargo install --path . --locked`.

## CLI version

Run `tapa --version` (or `tapa -V`) to identify the installed binary.
Builds from a checkout include the UTC build time and abbreviated Git
commit, even with `cargo build --release` or `./install.sh`. A `-dirty`
suffix indicates uncommitted changes to the CLI build inputs. If Git
metadata is unavailable, the build uses `GITHUB_SHA` or reports `unknown`.
Set `SOURCE_DATE_EPOCH` to supply a reproducible build timestamp.

The crate packaged for crates.io prints only the name and version.
Run `./tests/package.sh` to build the Cargo archive and check that output
locally without publishing.

## One manual, two outputs

From the repository root, try the [Pergamon manual](examples/pergamon/pergamon.typ).

```sh
tapa watch examples/pergamon/pergamon.typ
```

Open [the guide](http://127.0.0.1:8798/), [a parameter](http://127.0.0.1:8798/api/print-bibliography/#sorting)
or [the PDF](http://127.0.0.1:8798/manual.pdf). Stop with Ctrl-C.

For your own library, copy the [Typst package](package/) into your project
or install it in your local Typst package directory. Choose the import
yourself. The [minimal example](examples/minimal/manual.typ) uses a path
inside this repository. A local package works like this in `manual.typ`.

````typ
#import "@local/tapa:0.1.0": manual, reference
#import "@preview/tidy:0.4.3"
#show: manual.with(title: "Shapes")

= A row of tiles

```example
#for n in (1, 2, 3) { tile(size: n * 10pt) }
```

= Reference

#reference(tidy.parse-module(read("lib.typ")), show-outline: false)
````

Run `tapa watch` from the package root. Both commands look for
`manual.typ` first, then a file named after `package.name` in `typst.toml`,
such as `pergamon.typ`. You can also pass a source path directly.
The working directory is the project root. Example imports are relative
to the manual's directory. The author controls the PDF layout with ordinary
Typst. The same show rule creates the website when compiling a bundle.

## Publishing versions

From the package root, run

```sh
tapa build                    # web/dev/
tapa build --release          # read package.version from typst.toml
tapa build --release 0.8.0    # specify the version explicitly
```

Choose one of the two release forms. Build from the checkout you want to
document. Tapa never checks out tags, commits files, or uploads the site.
An explicit version must match the nearest package manifest between the
manual and the working directory. Without a manifest, supply a version.
For a different entry, put its path before `--release`.

```sh
tapa build examples/pergamon/pergamon.typ --release
tapa build examples/pergamon/pergamon.typ
```

Each build replaces one edition and refreshes the shared assets and
navigation. The root serves the highest stable semantic version, even if
you rebuild an older release later. With only prereleases it serves the
highest prerelease. Before the first release it serves development.
Release builds pass the release number as both `sys.inputs.edition` and
`sys.inputs.version` for the site and PDF. Development uses edition `dev`.

Use a dedicated directory. Commit the whole `web/` tree, including
`.tapa` markers, `.nojekyll` and `_tapa/`, and deploy it to a static
HTTP host with JavaScript and WebAssembly MIME types. Tapa refuses to
replace an unmarked nonempty directory. A failed build leaves the old
site in place. If two output paths refer to the same file on your filesystem
(for example, `tile` and `Tile` on a case-insensitive volume), the build
stops and reports the collision. Use `--out PATH` consistently to choose
another directory.

The version menu reads `_tapa/versions.json`. Adding a release updates
the menu on existing pages without recompiling the old manuals. The menu
tries to keep your current section or symbol and falls back to the API
overview or guide if the target is missing. All editions share the theme
and browser compiler. Example programs, dependencies, illustrations,
custom CSS and PDFs belong to the edition that generated them. Keep generated
bibliographies in version control with their corresponding editions.

## Editing with live reload

Run `tapa watch` to preview both outputs. The default preview is at
http://127.0.0.1:8798/. Set `--port 9000` to change it. Watch builds
development in a temporary directory, including at the preview root.
It reads existing releases in `web/` (or `--out PATH`) without changing
the published files. Both commands accept `--inline` and `--no-playground`.

During a watch session, prose edits reuse the rendered examples and the
browser editor. Changing an example or a file it reads rechecks only the
affected examples. Examples that read today's date run on every build.
The editor bundle updates when its dependencies change. Restarting watch
starts a fresh build.

In an interactive terminal each rebuild replaces the previous progress and
diagnostics in place. The watch header stays visible. Redirected output
and basic terminals retain a plain-text log of every build.
The preview URL appears once the first successful build is ready, including
after recovery from a startup error. Subsequent edits show the changed path.
Each successful build ends with elapsed time and output counts.
Use `tapa watch --verbose` (or `-v`) to see packaging and compression
details and all Typst warnings. By default Tapa hides the experimental
bundle notice and the warning about ignored vertical spacing in HTML.
Set `NO_COLOR=1` to disable terminal colors.

Watch reuses the native compiler and monitors file dependencies from the
guide, PDF and example projects. On save it verifies affected examples, rebuilds
and reloads your current page at the same scroll position. Browser editor
edits are discarded on reload. Errors appear in the terminal and over the
last good page until a build succeeds. Reload code is injected only by the
preview server. Changes to the Rust code or embedded runtime require a new
binary and a restart.

## Guide and API

The manual can include arbitrary Typst, subject to Typst's HTML export
limitations. Call `reference(tidy.parse-module(...))` wherever the reference
should appear. Tidy renders in place for PDF. The HTML guide gets links
and the native bundle produces a page per definition. Use unique Tidy
label prefixes for modules exporting the same names. No chapter declaration
or outline file is required.

To give the reference its own tab and keep its introduction and groups
together, wrap the chapter in `api` from the Tapa package.

```typ
#api[
  = API reference
  == Drawing
  #reference(tidy.parse-module(read("lib.typ")), show-outline: false)
]
```

The website moves that chapter to `api/index.html`. The PDF keeps it in
place. Without an explicit chapter, Tapa builds a symbol index from
the references and leaves their links in the guide.

## Links and appearance

Use a Typst label such as `<sec:citation-styles>` to keep
`/#citation-styles` stable when you rename a heading. Unlabelled headings
use their text, with numeric suffixes for duplicates. Tidy parameters use
their names, for example `/api/cite/#form`.

For a show rule that should also reach the introduction, API overview and
symbol descriptions, put it **before** the manual rule. See the
[styled manual](tests/fixtures/styled.typ) and its [stylesheet](tests/fixtures/studio.css).

```typ
#set page(margin: 25mm)
#show heading: set text(fill: navy)
#show strong: it => [«#it.body»]
#show: manual.with(title: "Shapes", css: read("custom.css"))
```

The margin and heading color affect print. The rule for strong text changes
the content in both outputs. A rule for strong text placed after the manual
rule applies to the following guide content and the PDF. The separate API
web pages and introduction are outside that rule’s scope.

Use CSS for web typography, including `.heading`. Tapa generates the HTML
heading elements and their anchors. A rule such as
`#show heading: it => it.body` after the manual rule removes the heading
element from the guide, along with its anchor and navigation entry.

Use `navbar` to add inline content after the PDF link on every web page.
For multiple links, put each `#link` in the same Typst content block.
This example links to the GitHub repository listed in `typst.toml` and its issue tracker.

```typ
#let repo = toml("typst.toml").package.repository
#show: manual.with(
  title: "Shapes",
  navbar: [
    #link(repo)[GitHub ↗]
    #link(repo + "/issues")[Issues ↗]
  ],
)
```

Tapa hides this content at viewport widths of 440px or less. It never
appears in the PDF.

Pass `css: read("custom.css")` to `manual.with`. Tapa copies the stylesheet
into each edition and loads it after the defaults on every page.

```css
.site-header .brand { color: #226855; }
.layout.guide .content { font-size: 1.1rem; }
.layout.api.symbol .parameter { border-color: #226855; }
```

The header exposes `.header-inner`, `.version`, `.guide-link`, `.api-link`,
`.pdf-link` and `.navbar-extra`. Inside `.layout`, use `.sidebar`, `.search`, `.chapters`,
`.chapter-group`, `.symbols`, `.content` and `.outline`. Style the body with
`.introduction`, `.heading`, `.example`, `.playground`, `.signature` and
`.parameter`. The API index has `.layout.api.overview`.

Listings and the live editor share `--code-font`, `--code-size`,
`--code-leading`, `--code-color` and `--code-background`. Set these on
`:root` so they also apply in the expanded editor. Customize token colors
with `.syntax-function`, `.syntax-keyword`, `.syntax-string`, `.syntax-variable`,
`.syntax-number`, `.syntax-comment` and `.syntax-symbol`. The editor reuses
Typst's highlighting for published lines. New Typst and BibTeX lines use
a lightweight highlighter that can differ on complex syntax.

## Named example fences

Start with `#show: manual` to enable `example` fences. Each example
imports `lib.typ` with a wildcard by default. Change the entry point with
`#show: manual.with(library: "src/main.typ")` or use `library: none` for
a complete program. A named fence can wrap a short snippet in arbitrary
hidden setup and teardown.

````typ
#import "/package/lib.typ": manual, define-example
#show: manual

#show: define-example(
  "citation-example",
  files: ("bibliography.bib": read("bibs/bibliography.bib")),
  template: ```typ
    #add-bib-resource(read("bibliography.bib"))
    #refsection(style: authoryear-style())[
      // example
      #print-bibliography()
    ]
    ```,
)

```citation-example
#cite("bender20:_climb_nlu", form: "t")
```
````

The standalone `// example` line marks the insertion point. Its indentation
is applied to each snippet line. The reader sees just the snippet and the
rendered result. The toolbar’s Copy button copies the visible snippet. Try it! opens the complete program with the visible lines
highlighted until edited. Pass `preview: false` to omit the result.

A show rule applies to the remainder of its Typst scope. Put it inside a
content block to introduce or override a fence temporarily. This also
works for the default `example` fence.

````typ
#[
  #show: define-example("example", template: ```typ
    #set text(fill: red)
    // example
    ```)
  ```example
  Red text
  ```
]

```example
Back to normal
```
````

Fences inside Tidy comments use the rules active at the `reference` call,
even in separate HTML pages. An explicit `example` in the Tidy scope
continues to take precedence for Tidy's built-in example syntax.
See [the scope fixture](examples/scopes/manual.typ).

For a data example, set `file: "data.csv"` and `lang: "csv"`. The snippet
becomes the editable CSV file and the template is the entire Typst program
without a marker. Supply other files with `files:` as needed.

For a one-off full program, `example(source)` accepts text or a raw block.
To show a snippet, pass it as `source` and put the surrounding program in
`template:` with one standalone `// example` line. This lower-level
helper defaults to listing only. Enable `preview: true` to include output,
or use `preview[...]` directly for an illustration in the manual's context.

## Typst alone

With Typst 0.15, the same source also works independently of the Rust tool.

```sh
typst compile --root . --features html,bundle --format bundle examples/pergamon/pergamon.typ plain
typst compile --root . examples/pergamon/pergamon.typ plain/manual.pdf
```

This produces the guide, navigation, API pages, inline illustrations and
example data. The Rust build adds standalone rendered results for named
fences in HTML and the matching PDF. The PDF uses previews collected from
the HTML examples, so PDF-only examples receive listings alone. HTML and bundle export are experimental. Tidy emits a harmless
warning about ignored vertical spacing in HTML.

## What Rust adds

- The CLI compiles each example at two page widths for desktop (440 pt)
  and mobile (240 pt) layouts. This checks compilation with paged Typst.
  Inspect the resulting illustrations to check how they look. Only a successful build reaches the destination.
- The optimizer preserves SVG dimensions and shares identical glyph symbols
  per page. The default emits a deterministic gzip archive next to each
  illustrated page. Browser JavaScript restores the figures. Use `--inline`
  to keep deduplicated illustrations readable without JavaScript.
- The playground bundles the source and binary dependencies observed during
  example compilation. **Review these files before publishing** since local
  files read by examples become public too. Opening an example keeps its
  published illustration. A worker loads the compiler on the first edit
  or when there is no illustration. Resetting or undoing all edits restores
  the published result. The editor previews changes automatically. **Expand** puts
  source and output side by side on wide screens. **Done** keeps edits
  until the page reloads. **Reset** restores the original files. The ZIP
  download includes the current files, bundled dependencies and licenses.

## Tests

```sh
cargo test --locked -- --nocapture
cargo clippy --locked --all-targets -- -D warnings
tt --root . run
```

Run `./tests/install.sh` to check a fresh local install, replacement of a
stale symlink and protection of a copied package. It uses a temporary home
and Cargo install directory.

The Rust tests follow listings and editable inputs through Typst compilation,
SVG optimization and publication. They also check failed builds, watch recovery
and version selection. Tytanic checks the package helpers and compares a
[printed page](tests/print/ref/1.png) against a reviewed reference. Inspect
`tests/print/out/1.png` and the diff before using `tt --root . update print`
to accept an intentional layout change.

For the rendering suite, install Poppler (`pdftotext` and `pdftoppm`), Node.js
and Playwright with Chromium. From the repository root, run

```sh
cargo build --locked
node tests/render.cjs
node --test tests/styles.cjs
```

This builds both inline and compressed editions in a temporary directory.
It verifies text and swatch placement in the generated PDF, compares browser
screenshots at desktop and phone widths, and checks navigation, search,
API defaults and illustration fallbacks. It also checks custom print styling
and computed CSS in the guide, API pages and both editor layouts.
The [regression suite](tests/styles.cjs) covers numbered API links,
Unicode routes, edition changes, navigation and editor contrast.
Set `TAPA` to test another binary
or `CHROMIUM_PATH` to use an existing Chromium executable.

For live editing tests, serve this manual with `cargo run --locked -- watch`.
Run `node tests/playground.cjs` in another terminal. Pass the site URL as an
argument for a different port.
The test checks the original SVG and its dimensions before and after opening
each example at desktop and phone widths. It also checks live compilation,
undo, reset, reopening edits and isolation of input files between examples.

## Prototype limits

- Each build compiles a single edition. The package author manages
  release checkouts and deployment. Older editions use the current
  browser compiler. The original compiler version is not pinned per release.
- Browser packaging handles literal package specifiers by rewriting quoted
  names to mounted paths. Computed imports, conditional files unseen in the
  tests, arbitrary fonts and package-root absolute paths can still fail.
  Native and browser compilers may differ. The preview server is for local use.
- The optimizer targets Typst 0.15's inline frame markup and glyph identifiers.
  It does not optimize general external SVG files.

## Provenance

The MIT-licensed example and initial helpers come from Pergamon at e6b4731.
The manual copy adapts the helpers and uses named fences for runnable examples. The browser assets in runtime/ include the compiler and renderer
from @myriaddreamin/typst-ts-web-compiler and typst-ts-renderer 0.7.0
(Apache-2.0) and the Libertinus Serif (OFL) and DejaVu Sans Mono fonts from typst-assets. Their licenses are included.
The binary embeds these assets so contributors can build without npm.


The site layout and browser editor are adapted from Pergamon’s web manual.
The browser-only CodeMirror and fflate bundle in `runtime/editor-deps.js`
is built from `tooling/editor-deps.js` with esbuild (`--bundle --format=esm
--minify --legal-comments=inline`). Versions and license texts are in
`runtime/editor-licenses.txt`. The Rust CLI uses the checked-in bundle.
