# typdoc

A prototype for publishing ordinary Typst manuals with Tidy references. The
Typst package generates the HTML pages and links. One Rust binary embeds
Typst 0.15.1, verifies examples, compiles PDFs, optimizes SVGs and optionally
ships a browser playground and serves the finished site on localhost.
No Node, Python or external Typst executable is needed for the Rust build.

## Run the Pergamon demo

Run from the repository root with recent stable Rust and Cargo. First use
downloads the Rust dependencies and any missing Typst Universe packages.

```sh
cargo run --locked -- examples/pergamon/site.typ --pdf examples/pergamon/pergamon.typ --playground --serve 8798
```

Open [the guide](http://127.0.0.1:8798/) or
[print-bibliography](http://127.0.0.1:8798/api/print-bibliography/).
Stop with Ctrl-C. Omit `--serve 8798` to build only. Serve an existing
build with `cargo run --locked -- --serve 8798`. The server binds to
loopback and serves static files. It does not watch sources.

The positional command above makes a standalone export in `dist/`.
Use `typdoc build` for a versioned website.

## Publishing versions

From a package directory containing `site.typ`, run

```sh
typdoc build                    # docs/dev/
typdoc build --release          # read package.version from typst.toml
typdoc build --release 0.8.0    # specify the version explicitly
```

Choose one of the two release forms. Build from the checkout you want to
document. Typdoc never checks out tags, commits files, or uploads the site.
An explicit version must match the nearest package manifest between the
site entry and the working directory. Without a manifest, supply a version.
For a different entry, put its path before `--release`.

```sh
typdoc build examples/pergamon/site.typ --release --pdf examples/pergamon/pergamon.typ --playground
typdoc build examples/pergamon/site.typ --pdf examples/pergamon/pergamon.typ --playground
typdoc --serve 8798
```

Each build replaces one edition and refreshes the shared assets and
navigation. The root serves the highest stable semantic version, even if
you rebuild an older release later. With only prereleases it serves the
highest prerelease. Before the first release it serves development.
Release builds pass the release number as both `sys.inputs.edition` and
`sys.inputs.version` for the site and PDF. Development uses edition `dev`.

Use a dedicated directory. Commit the whole `docs/` tree, including
`.typdoc` markers, `.nojekyll` and `_typdoc/`, and deploy it to a static
HTTP host with JavaScript and WebAssembly MIME types. Typdoc refuses to
replace an unmarked nonempty directory. A failed build leaves the old
site in place. Use `--out PATH` consistently to choose another directory.

The version menu reads `_typdoc/versions.json`. Adding a release updates
the menu on existing pages without recompiling the old manuals. The menu
tries to keep your current section or symbol and falls back to the API
overview or guide if the target is missing. All editions share the theme
and browser compiler. Example programs, dependencies, illustrations and
PDFs belong to the edition that generated them.

## Editing with live reload

From the repository root, run

```sh
cargo run --locked -- watch examples/pergamon/site.typ --pdf examples/pergamon/pergamon.typ --playground
```

With the binary on PATH, use `typdoc watch` in a project with a `site.typ`
entry point. Supply a different entry as the first argument. The default
preview is at http://127.0.0.1:8798/. Set `--port 9000` to change it.
Watch builds development in a temporary directory, including at the
preview root. It discovers releases in `docs/` (or `--out PATH`) without
writing there. The normal `--inline`, `--pdf` and `--playground` options
work after `watch`. Stop with Ctrl-C.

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
Use `typdoc watch --verbose` (or `-v`) to see packaging and compression
details and all Typst warnings. By default typdoc hides the experimental
bundle notice and the warning about ignored vertical spacing in HTML.
Set `NO_COLOR=1` to disable terminal colors.

Watch reuses the native compiler and monitors file dependencies from the
guide, PDF and example projects. On save it verifies affected examples, rebuilds
and reloads your current page at the same scroll position. Browser editor
edits are discarded on reload. Errors appear in the terminal and over the
last good page until a build succeeds. Reload code is injected only by the
preview server. Changes to the Rust code or embedded runtime require a new
binary and a restart.

## Start small

See [the minimal manual](examples/minimal/manual.typ) and its
[site entry point](examples/minimal/site.typ). Copy the [package](package/)
into a project and adjust the import. The project root for the CLI is
the working directory. Examples run relative to the site entry point's
directory, so put it next to the library entry point.

```sh
cargo run --locked -- examples/minimal/site.typ --out dist-minimal --inline
```

The manual can include arbitrary Typst, subject to Typst's HTML export
limitations. Call `reference(tidy.parse-module(...))` wherever the reference
should appear. Tidy renders in place for PDF. The HTML guide gets links
and the native bundle produces a page per definition. Use unique Tidy
label prefixes for modules exporting the same names. No chapter declaration
or outline file is required.

To give the reference its own tab and keep its introduction and groups
together, wrap the chapter in `api` from the typdoc package.

```typ
#api[
  = API reference
  == Drawing
  #reference(tidy.parse-module(read("lib.typ")), show-outline: false)
]
```

The website moves that chapter to `api/index.html`. The PDF keeps it in
place. Without an explicit chapter, typdoc builds a symbol index from
the references and leaves their links in the guide.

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
Standalone `// begin` and `// end` lines mark visible excerpts. This lower-level
helper defaults to listing only. Enable `preview: true` to include output,
or use `preview[...]` directly for an illustration in the manual's context.

## Typst alone

With Typst 0.15, the same source also works independently of the Rust tool.

```sh
typst compile --root . --features html,bundle --format bundle examples/pergamon/site.typ plain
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
- `--playground` bundles the source and binary dependencies observed during
  example compilation. **Review these files before publishing** since local
  files read by examples become public too. A worker loads the compiler on
  first use. The editor previews changes automatically. **Expand** puts
  source and output side by side on wide screens. **Done** keeps edits
  until the page reloads. **Reset** restores the original files. The ZIP
  download includes the current files, bundled dependencies and licenses.

## Tests

```sh
cargo test --locked -- --nocapture
cargo clippy --locked --all-targets -- -D warnings
tt --root . run
```

The Rust tests exercise watch recovery, build three fixtures, check links and example indices, inspect
the PDF and figure archive, and cover nested SVGs and conflicting glyphs.
Tytanic checks paged rendering and excerpt handling. To smoke-test the
browser, open Try it! on the first listing and edit the bibliography.
Check the reference on a narrow screen too.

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
The manual copy adapts the helpers and uses named fences for two citation examples. The browser assets in runtime/ include the compiler and renderer
from @myriaddreamin/typst-ts-web-compiler and typst-ts-renderer 0.7.0
(Apache-2.0) and Libertinus Serif (OFL). Their licenses are included.
The binary embeds these assets so contributors can build without npm.


The site layout and browser editor are adapted from Pergamon’s web manual.
The browser-only CodeMirror and fflate bundle in `runtime/editor-deps.js`
is built from `tooling/editor-deps.js` with esbuild (`--bundle --format=esm
--minify --legal-comments=inline`). Versions and license texts are in
`runtime/editor-licenses.txt`. The Rust CLI uses the checked-in bundle.
