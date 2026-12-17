#import "package/lib.typ": manual, define-example, reference, api
#import "@preview/tidy:0.4.3"

#let summary = [
  Tapa turns a Typst manual into a website and a PDF. It runs your
  examples and builds an API reference from your source comments.
]
#set document(title: "Tapa")
#set page(margin: (x: 25mm, y: 19mm), numbering: "1")
#set text(size: 10pt)
#show: manual.with(
  title: "Tapa",
  description: summary,
  navbar: link("https://github.com/alexanderkoller/tapa")[GitHub ↗],
  library: "examples/minimal/lib.typ",
)
#let paged(body) = context if target() == "paged" { body }
#paged[
  #text(size: 26pt, weight: "bold")[Tapa]
  #parbreak()
  #summary
]

= Write your first manual <sec:start>

The Shapes package has one function, `tile`. We’ll show readers how to
draw two squares of different sizes, then document the `size` argument.

== Set up the project

Start in a checkout of the #link("https://github.com/alexanderkoller/tapa")[Tapa repository]
with Rust and Cargo installed. On macOS or Linux, the installer builds
the program and links the Typst package to this checkout. It checks both
by building a small manual. Keep the checkout in place while using the
local package.

```sh
./install.sh
mkdir shapes
cd shapes
```

All subsequent commands for Shapes run in `shapes/`. You will create
two files here. The first, *`lib.typ`*, contains the function you want to
document. Copy the comments too. We will use them to generate the reference.

#raw(read("examples/minimal/lib.typ").trim(), lang: "typ", block: true)

The second file, *`manual.typ`*, contains the instructions for the reader.
Here is the complete first version.

````typ
#import "@local/tapa:0.1.0": manual
#show: manual.with(title: "Shapes")

= Drawing a square

Use `tile()` for a 16 pt square. Pass `size` to change the side length.

```example
#tile() #tile(size: 32pt)
```
````

== Check the result

Run `tapa watch` and open #link("http://127.0.0.1:8798/")[http://127.0.0.1:8798/].
Under *Drawing a square* you should see the two calls and their result.

```example
#tile() #tile(size: 32pt)
```

The second square has twice the side length of the first.
Change `32pt` to `16pt` in `manual.typ` and save. Both squares should now
have the same size. Open *PDF* to check the printed version. Restore
`32pt` before continuing. Leave `watch` running while you edit.

#paged(pagebreak(weak: true))
= How an example gets its result <sec:examples>

The first line of `manual.typ` imports only `manual`. How, then, can the
example call `tile`? The answer is that Tapa compiles two separate
Typst documents.

The first document is the manual itself. The line
`#show: manual.with(title: "Shapes")` applies a Typst show rule to the
rest of this document. The rule recognizes a code block whose opening
backticks carry the name `example`. It records the code for Tapa to
run. A block named `typ` simply displays code, which is useful when you
want to discuss an incomplete expression.

The second document is the example. For each `example` block, Tapa
constructs a separate program called `main.typ`. By default it adds an
import of the file `lib.typ` next to the manual. For Shapes the program is

```typ
#import "lib.typ": *
#tile() #tile(size: 32pt)
```

The import makes `tile` available to the example. Tapa compiles this
program and places the result below the two calls. The website’s *Copy*
button copies just the calls. *Try it!* opens the program with its import
so the reader can edit and rerun it. These edits stay in the browser.
Reloading the page discards them.

== Choose the library for your examples

When you adapt Shapes to your own project, keep the two imports distinct.
The import `#import "@local/tapa:0.1.0": manual` loads Tapa itself.
The `library` argument of `manual` locates the package you are documenting.
If you move the Shapes function to `src/shapes.typ`, change the show rule
to match.

```typ
#show: manual.with(title: "Shapes", library: "src/shapes.typ")
```

For a tutorial on Typst syntax, you might have no package at all. In that
case, set `library: none`. Each example must then supply its own imports.
In the rest of this guide we keep Shapes in `lib.typ`.

== Decide what belongs in the manual

A definition such as `#let side = 32pt` in the manual is local to that
document. An example that calls `tile(size: side)` would therefore fail
with an unknown variable. Put the definition inside the example if
readers need it to understand the code. Later we will see how to supply
the same definition to several examples.

If you only want to illustrate content already defined in the manual,
import `preview` from Tapa and write `#preview[...]` around that content.
It uses the manual’s definitions and produces an illustration without
a separate editable program.

#paged(pagebreak(weak: true))
= Generate a function reference <sec:reference>

The example teaches readers how to draw a larger square. Someone looking
up `tile` may have a narrower question. Does `size` specify the side
length or the area? The answer is already in the comment above `tile`
in `lib.typ`. We can use that comment as the source of the reference.

== Read the documentation from the library

Tidy is a Typst package that reads documentation comments. In the Shapes
library, the first line beginning with `///` describes the function.
The next line, `/// -> content`, says that the function returns Typst
content. The comment immediately above `size` describes that parameter.
Tidy reads its default value, `16pt`, from the function definition.

Replace the first import in `manual.typ` with these two lines. Keep the
show rule and the rest of the guide.

```typ
#import "@local/tapa:0.1.0": manual, api, reference
#import "@preview/tidy:0.4.3"
```

Append the following chapter after the example’s closing backticks.

```typ
#api[
  = Shapes reference

  #reference(tidy.parse-module(read("lib.typ")), show-outline: false)
]
```

Read the nested calls from the inside out. `read` returns the source text
of the library, including the comments. `tidy.parse-module` turns this
text into descriptions of the documented definitions. `reference` uses
those descriptions to typeset the entries. We omit Tidy’s own outline
because Shapes has only one entry.

The path in `read` determines which source file Tidy documents. It is
independent of `library`, which controls what the examples import.
This lets you use one public entry point for all examples while
documenting several source files separately.

== Find the entry in each output

Save the manual. On the website, open *API* and follow `tile()` to its
own page. The `size` entry should say “Length of each side.” In the PDF,
the entry follows the guide under *Shapes reference*. Edit that sentence
in `lib.typ` and save to update both versions.

The `api` wrapper determines where the chapter goes. It moves the whole
chapter, including any introductory prose, to the website’s API overview.
The chapter keeps its position in the PDF. If you prefer to introduce
functions where you discuss them, put `reference` directly in the guide.
The website then leaves links there and builds a separate index.

For a larger library, you can group several calls to `reference` under
headings inside `api`. If two modules define the same name, give their
Tidy documents different label prefixes so the entries have distinct
links.

#paged(pagebreak(weak: true))
= Reuse setup across examples <sec:templates>

Suppose a chapter compares each tile to a standard size. Every example
needs the same definition of `side`, but repeating it would obscure the
expression that changes. We can define a new kind of code block that
supplies this line automatically.

== Give a block a name

Add `define-example` to the list of imports from `"@local/tapa:0.1.0"`.
Insert the following rule and block in the guide, before `#api[`.
The name `comparison` connects the block to its rule.

````typ
#show: define-example("comparison", template: ```typ
  #let side = 16pt
  // example
  ```)

```comparison
#tile(size: side) #tile(size: 2 * side)
```
````

The template is a program with one missing piece. Tapa replaces the
line `// example` with the contents of the block. The marker must appear
exactly once on a line of its own. The usual library import still comes
first, so the complete program is

```typ
#import "lib.typ": *
#let side = 16pt
#tile(size: side) #tile(size: 2 * side)
```

Readers see only the part they are meant to vary and the resulting squares.

#show: define-example("comparison", template: ```typ
  #let side = 16pt
  // example
  ```)
```comparison
#tile(size: side) #tile(size: 2 * side)
```

The rule applies to subsequent `comparison` blocks in the same Typst
scope. Ordinary `example` blocks keep their original meaning. To limit a
rule to one section, enclose the rule and its uses in a content block
`#[...]`. A heading alone does not end a Typst scope.

When a named block appears in a documentation comment, Tapa uses the
rules active where you call `reference`. This is why the definition must
precede that call even if the website displays the example on another page.

== Show part of a single program

For a single example, add `example` to the import from Tapa and give it
the complete program, including imports. Put `// begin` and `// end` on
separate lines around the portion to display. The function defaults to
a listing alone. Pass `preview: true` to show the result as well.

````typ
#example(```typ
  #import "lib.typ": *
  #let side = 16pt
  // begin
  #tile(size: 2 * side)
  // end
  ```, preview: true)
````

#paged(pagebreak(weak: true))
= Let readers change the input data <sec:data>

So far readers have changed the Typst code to change the squares.
Suppose instead that Shapes reads a column of side lengths from a CSV
file. To teach the file format, we want readers to edit the numbers
while the program that reads them stays the same.

== Use a block as a file

Insert the following rule and block after the comparison example.
The `file` argument names the file that receives the contents of the block.
The `lang` argument selects the highlighting language for the listing.

````typ
#show: define-example("sizes", file: "sizes.csv", lang: "csv",
  template: ```typ
    #for row in csv("sizes.csv") {
      tile(size: int(row.first()) * 1pt)
    }
    ```)

```sizes
12
24
18
```
````

Tapa now creates two files for the example. It puts the three numbers
in `sizes.csv` and the program in `main.typ`. Since the numbers already
have a destination, the template needs no `// example` marker. The
automatic import still makes `tile` available in `main.typ`.

Each row has one field. The loop converts that field to an integer and
multiplies it by one point to obtain a Typst length. The middle row
therefore produces the largest square.

#show: define-example("sizes", file: "sizes.csv", lang: "csv",
  template: ```typ
    #for row in csv("sizes.csv") {
      tile(size: int(row.first()) * 1pt)
    }
    ```)
```sizes
12
24
18
```

Choose *Try it!* and change `24` to `6` in `sizes.csv`. The middle square
should become the smallest. Entering `6pt` instead produces an error
because `int` expects the number alone. *Reset* restores the original files.

== Supply a file from disk

If the subject of the lesson is the loop, show the Typst code and supply
the data separately. Save the three numbers in `sizes.csv` next to
`manual.typ`. Add this argument to `manual.with` to make the data
available to ordinary `example` blocks.

```typ
files: ("sizes.csv": read("sizes.csv"))
```

The key on the left names the file inside each example. The expression
on the right reads its contents when Tapa compiles the manual. The
paths can differ. Reserve `main.typ` for the program itself.

#paged(pagebreak(weak: true))
= Prepare the website and PDF <sec:watch>

== Control the appearance of each output

Both outputs share the guide’s text, headings and examples. The website
also has a header and navigation. The `title` argument supplies the site
name. To add a sentence below the title, set `description`. To design
the whole opening yourself, supply `introduction` in place of the default
title and description.

Use `navbar` to add links after the PDF link on every web page.
For multiple links, put them in a single content block. If `typst.toml`
lists your GitHub repository, you can link to both the code and the issue tracker.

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

Tapa spaces the links automatically and hides them on screens up to 440 pixels wide.

To change the site’s appearance, save the following rule as `custom.css`
next to `manual.typ`. It changes the color of the site name.

```css
.site-header .brand { color: #226855; }
```

Replace the show rule in Shapes with the following lines. The first
line sets the PDF margins. The show rule loads the stylesheet after
Tapa’s default styles on every web page.

```typ
#set page(margin: 25mm)
#show: manual.with(title: "Shapes", css: read("custom.css"))
```

To color printed headings, put `#show heading: set text(fill: navy)`
before the manual rule. For web headings, add `.heading { color: navy; }`
to the stylesheet. Replacing a guide heading with plain text in a show
rule can remove its web address and its entry in the navigation.

Put content transformations that should reach all pages before the
manual rule too. For example, `#show strong: it => [«#it.body»]` in
that position adds quotation marks in the guide and the API descriptions.
After the manual rule, the same transformation reaches the following
guide content and the PDF but misses the separate API web pages.

The PDF begins with the content you write. To give it a separate title,
add this line immediately after the show rule.

```typ
#context if target() == "paged" { text(size: 24pt)[Shapes] }
```

On the web a heading normally gets its address from its text. If other
documents link to a section, give it a label such as
`= Drawing a square <sec:drawing>`. You can then change the heading and
keep the address ending in `#drawing`.

== Check the examples before publication

Tapa compiles each web example at widths of 440 pt and 240 pt.
A successful build tells you that the program ran at both widths.
Check the results in a wide and a narrow browser window to see whether
the labels remain readable and the illustrations fit. The PDF reuses
the web examples’ results. A block that appears only in the PDF will
therefore have a listing alone.

If a build fails while `tapa watch` is running, the previous page
remains visible with an error message. Correct the source and save
again. To see all Typst warnings, restart with `tapa watch --verbose`.
If the default port is busy, choose another with `--port 9000`.

If an example builds locally but fails in *Try it!*, check which files
the edited program reads. The browser receives the dependencies Tapa
observed during compilation. For instance, if changing a number causes
the program to open a second CSV file for the first time, that file may
be missing. Supply it explicitly with `files`. Computed imports and fonts
available only on your computer can also cause differences.

#paged(pagebreak(weak: true))
= Publish a manual <sec:publish>

While you edit, `tapa watch` serves a temporary copy of the development
manual. To keep the result, stop the server with Ctrl-C and run
`tapa build` in `shapes/`. The command writes a static site to `web/`.
Open `web/dev/manual.pdf` to inspect the PDF.

*Check which files readers can download.* By default the website includes
an editor with the example programs and their dependencies. If an example
reads a private dataset to draw a chart, readers may receive the entire
dataset. Use public sample data. To omit the editor and its dependency
bundle, run `tapa build --no-playground`. Tapa still checks the examples
and publishes their listings and results.

== Keep several versions online

An _edition_ is the guide, reference, examples and PDF for one version of
your package. The default build updates the development edition in
`web/dev/`. To keep the current Shapes manual as version 0.1.0, run

```sh
tapa build --release 0.1.0
```

You now have two editions. Further runs of `tapa build` update development
and leave the 0.1.0 manual available through the version menu. The site’s
home page opens the highest stable release. If there are only prereleases,
it opens the highest one. With no releases it opens development.
The preview server always opens development.

For a package with a `typst.toml`, use `tapa build --release` to read
`package.version` from the nearest manifest between the manual and the
project root. An explicit version must agree with that manifest. Tapa
builds the files currently on disk, so check out the source for the
intended release before you build it.

== Upload the site

Publish all of `web/` to a static HTTP server. The editions share files
in `_tapa/`, so uploading only `web/dev/` would leave the site without
its styles and scripts. Include the hidden `.tapa` markers and
`.nojekyll`. Configure the server to serve JavaScript and WebAssembly
with their correct media types. For figures that work with JavaScript
disabled, build with `--inline`.

To use another directory, pass `--out PATH` to both commands. The build
requires a dedicated directory and refuses to replace an unmarked
nonempty one. If compilation fails, the previous site remains in place.

== Build Tapa’s own manual

Both commands use `manual.typ` by default, then try a file named after
`package.name` in `typst.toml`. You can also give the source path explicitly.
From the Tapa repository root, the following commands build this manual
and preview it using the local Rust source.

```sh
cargo run --locked -- build manual.typ --out dist/tapa
cargo run --locked -- watch manual.typ --out dist/tapa
```

#paged(pagebreak(weak: true))
#api[
  = Tapa API

  Import the functions you need from Tapa’s `lib.typ`. The Shapes
  guide uses this import once it includes a reference chapter.

  ```typ
  #import "@local/tapa:0.1.0": manual, api, reference
  ```

  #let docs = tidy.parse-module(read("package/lib.typ"))
  #let group(..names) = {
    let section = docs
    section.functions = names.pos().map(name => docs.functions.find(fn => fn.name == name))
    section.variables = ()
    reference(section, show-outline: false)
  }
  #show: define-example("tapa", library: "package/lib.typ")

  == Write a manual
  Start with `manual` to configure the document. Use `code` to display
  source without running it and `preview` to illustrate a result using
  the manual’s own definitions.

  #group("manual", "code", "preview")

  == Document a library
  Use `reference` to turn a module’s comments into entries. Wrap the
  chapter in `api` to give those entries their own tab on the website.

  #[
    #show: define-example("tapa", library: "package/lib.typ",
      files: ("shapes.typ": read("examples/minimal/lib.typ")),
    )
    #group("reference", "api")
  ]

  #paged(pagebreak(weak: true))
  == Run examples
  Use `define-example` when several examples share setup. For a single
  program, `example` lets you choose which lines to show. The previews
  here show the resulting listings. Only the outer program runs.

  #group("define-example", "example")

  #paged(pagebreak(weak: true))
  == Process example source
  If you are building your own listing, use `expand-example` to insert
  a snippet into a template and `split-example` to recover the program
  and the lines to display.

  #group("expand-example", "split-example")
]
