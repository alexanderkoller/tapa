#import "@preview/tidy:0.4.3"

#import "@preview/zebraw:0.5.5" as _zebraw

// Paged-only compilers (including the playground) may omit the HTML API.
#let _target = if "target" in std { target } else { () => "paged" }

/// Display a code block without running it. The PDF uses Zebraw for syntax
/// highlighting. The website uses the original raw block.
///
/// Display a call to `tile` even when the manual has no definition of
/// `tile`. The source is a raw block, so Typst leaves the call unevaluated.
///
/// ```tapa
/// #code(raw("#tile(size: 24pt)", lang: "typ", block: true))
/// ```
/// -> content
#let code(
  /// A raw code block with its highlighting language.
  source,
) = context {
  if _target() == "html" { source } else { _zebraw.zebraw(source, lang: false) }
}

/// Typeset an illustration using the definitions in the manual. The website
/// gets a wide and a narrow rendering. The PDF places the content in a box.
///
/// Here the illustration uses the same side length as the surrounding text.
///
/// ```tapa
/// #let side = 18pt
/// A square with side length #side.
/// #preview(inset: 4pt)[#square(size: side, fill: teal)]
/// ```
/// -> content
#let preview(
  /// Content to typeset in the current document context.
  body,
  /// Border of the printed illustration.
  stroke: 1pt,
  /// Space inside the printed border.
  inset: 6pt,
) = context {
  if _target() == "html" {
    for (class, width) in (("wide", 440pt), ("narrow", 240pt)) {
      html.elem("div", attrs: (class: "preview-" + class),
        html.frame(block(width: width, inset: 3pt, body)))
    }
  } else { box(stroke: stroke, inset: inset, body) }
}

// The default variable style uses a stack, which drops its link target in HTML.
#let _base = tidy.styles.default
#let web-style = (
  show-outline: _base.show-outline,
  show-type: _base.show-type,
  show-parameter-list: (fn, style-args: (:)) => html.elem("div", attrs: (class: "signature"), {
    raw(fn.name + "(")
    for (i, (name, info)) in fn.args.pairs().enumerate() {
      if i > 0 { [, ] }
      let arg = raw(name)
      if info.at("description", default: "") != "" {
        link(label(style-args.label-prefix + fn.name + "." + name.trim(".")), arg)
      } else { arg }
      if "types" in info { [: #info.types.join(" | ")] }
      if "default" in info {
        let value = info.default
        let short = value.len() <= 32 and not value.contains("\n")
        if "types" in info { [ = ] } else { [: ] }
        raw(if short { value } else { "…" })
      }
    }
    raw(")")
    if fn.at("return-types", default: none) != none { [ → #fn.return-types.join(" | ")] }
  }),
  show-parameter-block: (name, types, body, args, function-name: none, show-default: false, default: none) => html.elem("div", attrs: (class: "parameter"), [
    #heading(name, level: 5)
    #label(function-name + "." + name.trim("."))
    #if types.len() > 0 { raw(types.join(" | ")) }
    #parbreak()
    #body
    #if show-default [#parbreak() Default: #raw(default, lang: "typc")]
  ]),
  show-reference: _base.show-reference,
  show-example: _base.show-example,
  show-function: (fn, args) => html.elem("section", attrs: (class: "function"), _base.show-function(fn, args)),
  show-variable: (item, args) => html.elem("section", attrs: (class: "variable"), [
    #heading(item.name, level: args.first-heading-level + 1)
    #label(args.label-prefix + item.name)
    #if "type" in item { raw(item.type) }
    #eval(item.description, mode: "markup", scope: args.scope)
  ]),
)

// Named fences follow ordinary show-rule scope. Keep the matching stack so a
// reference can carry those same rules into its separate bundle documents.
#let _rules = state("tapa.rules", ())

/// Move this chapter to the website’s API overview, with a page per definition.
/// The paged manual keeps the chapter in the document flow.
///
/// Wrap the heading and introductory text together with the reference
/// so that all three appear on the API tab.
///
/// ```tapa
/// #import "@preview/tidy:0.4.3"
/// #api[
///   = Shapes reference
///   All sizes are side lengths.
///   #reference(tidy.parse-module(read("shapes.typ")), show-outline: false)
/// ]
/// ```
/// -> content
#let api(
  /// The full reference chapter, including its heading.
  body,
) = context {
  if _target() == "html" {
    [#metadata(body) <tapa-api>]
  } else { body }
}

#let _text(value) = if type(value) == str { value } else { value.text }

/// Split a runnable program into editor source, visible line ranges and a listing.
/// The result contains `main` without markers, `focus` as inclusive line
/// ranges starting at 1, and `excerpt` with common indentation removed.
///
/// The definition stays in the program, but the listing contains only
/// the call. The call occupies line 2 after the markers are removed.
///
/// ```tapa
/// #let parts = split-example(
///   "#let side = 12pt\n// begin\n#square(size: side)\n// end"
/// )
/// #raw(parts.excerpt)
/// #assert.eq(parts.focus, ((2, 2),))
/// ```
/// -> dictionary
#let split-example(
  /// Full source with optional standalone `// begin` and `// end` lines.
  source,
) = {
  let lines = ()
  let focus = ()
  let start = none
  for line in source.split("\n") {
    if line.trim() == "// begin" {
      assert(start == none, message: "Nested // begin in example")
      start = lines.len() + 1
    } else if line.trim() == "// end" {
      assert(start != none, message: "Unexpected // end in example")
      assert(start <= lines.len(), message: "Empty example region")
      focus.push((start, lines.len()))
      start = none
    } else {
      lines.push(line)
    }
  }
  assert(start == none, message: "Missing // end in example")
  if focus.len() == 0 { focus.push((1, lines.len())) }
  let excerpt = focus.map(((first, last)) => {
    let region = lines.slice(first - 1, last)
    let content = region.filter(line => line.trim() != "")
    assert(content.len() > 0, message: "Blank example region")
    let indent = calc.min(..content.map(line => line.find(regex("^ *")).len()))
    region.map(line => if line.trim() == "" { "" } else { line.slice(indent) }).join("\n")
  }).join("\n\n")
  (main: lines.join("\n"), focus: focus, excerpt: excerpt)
}

/// Run a complete program and show selected lines to readers. Enclose each
/// excerpt in standalone `// begin` and `// end` lines. Without markers,
/// the listing shows the whole program. Supply any imports in the program.
///
/// Keep the definition of `side` in the program while showing only the
/// call to `square`. The result below is the listing that readers see.
///
/// ```tapa
/// #example(
///   "#let side = 12pt\n// begin\n#square(size: side)\n// end",
/// )
/// ```
/// -> content
#let example(
  /// Complete main.typ program as text or a raw block.
  source,
  /// Additional paths mapped to strings or raw blocks.
  files: (:),
  /// Optional auxiliary file to show in place of the excerpt.
  display: none,
  /// Optional paged code renderer.
  highlighter: _zebraw.zebraw,
  /// Source highlighting language.
  lang: "typ",
  /// Show the result below the listing when building with the Tapa CLI.
  preview: false,
) = context {
  let program = split-example(_text(source))
  let inputs = (:)
  for (path, data) in files {
    assert(path != "main.typ", message: "main.typ is reserved for the example")
    inputs.insert(path, if type(data) == str { data } else { data.text })
  }
  let listing = if display == none { raw(program.excerpt, lang: lang, block: true) } else {
    let file = files.at(display)
    if type(file) == str { raw(file, block: true) } else { file }
  }
  let key = if preview { json.encode((program.main, inputs)) }
  if _target() == "html" {
    let spec = (main: program.main, focus: program.focus, files: inputs, display: display, preview: key)
    [#metadata(spec) <tapa-example>]
    let index = query(selector(<tapa-example>).before(here())).len()
    html.elem("div", attrs: (class: "example", data-example: str(index)), {
      listing
      if preview { html.elem("div", attrs: (data-tapa-preview: str(index))) }
    })
  } else {
    if highlighter != none { highlighter(listing, lang: false) } else { listing }
    if preview {
      let svg = sys.inputs.at("tapa-previews", default: (:)).at(key, default: none)
      if svg != none { block(image(svg, format: "svg", width: 100%)) }
    }
  }
}

/// Insert the snippet at the sole standalone marker and preserve indentation.
///
/// Inspect the program that a template produces. The two markers enclose
/// the inserted line so that `split-example` can recover the listing.
///
/// ```tapa
/// #let program = expand-example(
///   "#box(stroke: teal)[\n  // example\n]",
///   "A label",
/// )
/// #raw(program, block: true)
/// ```
/// -> str
#let expand-example(
  /// Template as text or a raw block.
  template,
  /// Visible snippet as text or a raw block.
  snippet,
) = {
  let lines = _text(template).split("\n")
  let slots = lines.filter(line => line.trim() == "// example")
  assert.eq(slots.len(), 1, message: "Expected exactly one standalone // example in the template")
  let indent = slots.first().split("//").first()
  let inserted = ("// begin", .._text(snippet).split("\n"), "// end")
  lines.map(line => if line == slots.first() {
    inserted.map(s => if s == "" { "" } else { indent + s }).join("\n")
  } else { line }).join("\n")
}

#let _render(rule, source) = {
  let files = rule.files
  let code = if rule.file == none {
    expand-example(rule.template, source)
  } else {
    files.insert(rule.file, raw(_text(source), lang: rule.lang, block: true))
    _text(rule.template)
  }
  let prefix = if rule.library == none { "" } else { "#import " + repr(rule.library) + ": *\n" }
  example(prefix + code, lang: rule.lang, files: files, display: rule.file, preview: rule.preview)
}

#let _apply(rules, body) = {
  if rules.len() == 0 { return body }
  let rule = rules.first()
  show raw.where(lang: rule.name, block: true): it => _render(rule, it)
  _apply(rules.slice(1), body)
}

#let _scoped(rule, body) = {
  _rules.update(stack => stack + (rule,))
  _apply((rule,), body)
  _rules.update(stack => stack.slice(0, -1))
}

/// Use as a show rule to run code blocks with a particular name. The rule
/// applies from its declaration to the end of the enclosing Typst scope.
///
/// Define an `accent` block that sets the text color for every snippet.
/// The listing below omits the setup. When you build a manual with this
/// rule, Tapa also renders the line in teal below the listing.
///
/// ````tapa
/// #show: define-example("accent", library: none,
///   template: "#set text(fill: teal)\n// example",
/// )
///
/// ```accent
/// A line in teal.
/// ```
/// ````
/// -> function
#let define-example(
  /// Name after the opening backticks. Choose a name distinct from `lang`.
  name,
  /// Program with one standalone `// example` line, or the whole program for an auxiliary file.
  template: "// example",
  /// Additional editable files.
  files: (:),
  /// Insert the snippet into this auxiliary file instead of main.typ.
  file: none,
  /// Language for highlighting the visible source.
  lang: "typ",
  /// Use `auto` to inherit the current example library, a path to import another
  /// library, or `none` to omit the import.
  library: auto,
  /// Show the compiled result below the listing. Setting this to `false` keeps the compilation check.
  preview: true,
) = {
  assert(name != lang, message: "Use a fence name distinct from its highlighting language")
  let rule = (name: name, template: template, files: files, file: file, lang: lang,
    library: library, preview: preview)
  body => context {
    let current = _rules.get().filter(rule => rule.name == "example")
    let resolved = if library != auto { library }
      else if current.len() > 0 { current.last().library } else { "lib.typ" }
    _scoped(rule + (library: resolved), body)
  }
}

// Tidy consumes the built-in example fence itself. Route that callback through
// the same renderer, leaving an explicit example function in user scope alone.
#let _tidy(doc, rules, style, opts) = {
  let defaults = rules.filter(rule => rule.name == "example")
  if defaults.len() > 0 and "example" not in doc.scope {
    let fallback = style.show-example
    let render(code, mode: "markup", ..args) = {
      if mode == "markup" { _render(defaults.last(), code) }
      else { fallback(code, mode: mode, inherited-scope: doc.scope, ..args) }
    }
    doc.scope.insert("example", render)
  }
  tidy.show-module(doc, style: style, ..opts)
}

/// Insert the documented definitions here in the PDF. On the website, insert
/// links here and generate one page for each documented definition.
///
/// Read the documented functions from `shapes.typ` and insert them under
/// a heading in the guide. The heading stays in the guide on the website.
///
/// ```tapa
/// #import "@preview/tidy:0.4.3"
/// #let shapes = tidy.parse-module(read("shapes.typ"))
/// = Drawing squares
/// #reference(shapes, show-outline: false)
/// ```
/// -> content
#let reference(
  /// Module returned by `tidy.parse-module`.
  doc,
  /// Options forwarded to `tidy.show-module`, such as `show-outline: false`.
  ..options,
) = context {
  if _target() == "html" {
    [#metadata((doc, options)) <tapa-reference>]
    html.elem("div", attrs: (class: "entries"), {
      for f in doc.functions + doc.variables {
        let suffix = if f in doc.functions { "()" } else { "" }
        link(label(doc.label-prefix + f.name + suffix), raw(f.name + suffix))
      }
    })
  } else { _tidy(doc, _rules.get(), _base, options) }
}

#let _symbols(doc) = {
  for f in doc.functions + doc.variables {
    let suffix = if f in doc.functions { "()" } else { "" }
    link(label(doc.label-prefix + f.name + suffix), f.name)
  }
}

#let _versions() = {
  let edition = sys.inputs.at("edition", default: "dev")
  let name = if edition == "dev" { "Development" } else { "v" + edition }
  html.elem("details", attrs: (class: "version", data-edition: edition))[
    #html.elem("summary", attrs: (aria-label: "Documentation version: " + name), name)
    #html.elem("section", attrs: (aria-label: "Documentation versions"))[
      #html.elem("a", attrs: (href: "#", aria-current: "page"), name)
    ]
  ]
}

// Use the author's label for cross-references, and readable names for Tidy
// entries and unlabeled headings. The counter is scoped to one HTML page.
#let _plain(body) = {
  if type(body) == str { body }
  else if type(body) != content { "" }
  else if body.has("text") { body.text }
  else if body.has("children") { body.children.fold("", (s, child) => s + _plain(child)) }
  else if body.has("body") { _plain(body.body) }
  else { " " }
}

#let _unique(used, slug) = {
  let id = slug
  let i = 1
  while id in used {
    i += 1
    id = slug + "-" + str(i)
  }
  id
}

#let _heading(it, section, ids) = context {
  if _target() != "html" { return it }
  let name = if section != "symbol" and it.has("label") {
    str(it.label).trim("sec:", at: start)
  } else { _plain(it.body) }
  let slug = lower(name).replace(regex("[^\\p{L}\\p{N}_-]+"), "-").trim("-")
  if slug == "" { slug = if section == "symbol" and it.level == 4 { "parameters" } else { "section" } }
  // Numbering can move the show rule's context between layout passes.
  // Read before this heading's own update so it never collides with itself.
  let id = _unique(ids.at(it.location()), slug)
  ids.update(list => list + (_unique(list, slug),))
  let level = calc.min(6, it.level + 1)
  html.elem("h" + str(level), attrs: (id: id, class: "heading"), {
    if it.numbering != none {
      counter(heading).display(it.numbering)
      " "
    }
    it.body
  })
}

// Wrap guide or reference content in the shared navigation and page layout.
#let _page(title, root, body, navbar: none, section: "guide", custom: false, key: none) = {
  // A chapter moved out of the numbered guide is referenced by its title.
  let ids = state("tapa.anchors." + if key == none { section } else { key }, ("top", "layout", "links", "navigation", "chapters", "menu"))
  show heading: it => _heading(it, section, ids)
  show ref: it => {
    let dest = it.element
    if dest != none and dest.func() == heading and dest.numbering == none {
      link(dest.location(), dest.body)
    } else { it }
  }
  let guide = section == "guide"
  let managed = "tapa-playground" in sys.inputs
  let shared = root + if managed { "../_tapa/" } else { "_tapa/" }
  html.elem("link", attrs: (rel: "preload", href: shared + "fonts/LibertinusSerif-Regular.otf",
    "as": "font", type: "font/otf", crossorigin: "anonymous"))
  html.elem("link", attrs: (rel: "stylesheet", href: shared + "style.css"))
  if custom { html.elem("link", attrs: (rel: "stylesheet", href: root + "custom.css")) }
  html.elem("script", attrs: (defer: "", src: shared + "site.js",
    data-playground: repr(sys.inputs.at("tapa-playground", default: false))))
  html.elem("header", attrs: (class: "site-header"))[#html.elem("div", attrs: (class: "header-inner"))[
    #html.elem("button", attrs: (id: "menu", aria-label: "Toggle navigation", aria-expanded: "false", aria-controls: "navigation"))[☰]
    #html.elem("a", attrs: (href: root + "index.html", class: "brand"), title)
    #if managed { _versions() }
    #html.elem("a", attrs: (href: root + "index.html", class: "guide-link", aria-current: if guide { "page" } else { "false" }))[Guide]
    #context if query(<tapa-api>).len() > 0 or query(<tapa-reference>).len() > 0 {
      html.elem("a", attrs: (href: root + "api/index.html", class: "api-link", aria-current: if guide { "false" } else { "page" }))[API #html.elem("span")[reference]]
    }
    #html.elem("a", attrs: (class: "pdf-link", href: root + "manual.pdf"))[PDF ↗]
    #if navbar != none { html.elem("span", attrs: (class: "navbar-extra"), navbar) }
  ]]
  html.elem("div", attrs: (id: "layout", data-section: section, class: "layout " + if guide { "guide" } else { "api " + section }))[
    #html.elem("nav", attrs: (id: "navigation", class: "sidebar", aria-label: if guide { "Guide" } else { "API reference" }))[
      #let search = if guide { "Search sections and symbols" } else { "Search symbols" }
      #html.elem("input", attrs: (type: "search", class: "search", placeholder: if guide { "Search guide & API" } else { "Search symbols" }, aria-label: search))
      #html.elem("div", attrs: (id: "links", class: "symbols"))[
        #context {
          let group = none
          for item in query(<tapa-reference>) {
            if not guide and query(<tapa-api>).len() > 0 {
              let headings = query(heading.where(level: 2).after(<tapa-api-start>).before(item.location()))
              if headings.len() > 0 and headings.last().location() != group {
                group = headings.last().location()
                html.elem("div", attrs: (class: "group"), link(group, headings.last().body))
              }
            }
            _symbols(item.value.first())
          }
        }
      ]
    ]
    #html.elem("main", attrs: (class: "content"))[
      #body
      #html.elem("footer", attrs: (class: "tapa-credit"))[
        Online documentation generated by #link("https://alexanderkoller.github.io/tapa")[Tapa #toml("typst.toml").package.version].
      ]
    ]
    #html.elem("aside", attrs: (class: "outline", aria-label: if guide { "In this chapter" } else { "On this page" }))
  ]
}

#let _overview(chapters, references) = {
  if chapters.len() == 0 {
    html.elem("h1")[API reference]
    for item in references {
      html.elem("div", attrs: (class: "entries"), _symbols(item.value.first()))
    }
  } else {
    [#metadata(none) <tapa-api-start>]
    for chapter in chapters {
      let body = chapter.value
      let rules = _rules.at(chapter.location())
      _rules.update(rules)
      _apply(rules, body)
      _rules.update(())
    }
  }
}

#let _site(title, body, description, introduction, navbar, css) = {
  let shared = "_tapa/"
  if css != none { asset("custom.css", if type(css) == str { bytes(css) } else { css }) }
  let page = _page.with(navbar: navbar, custom: css != none)
  for file in ("LibertinusSerif-Regular.otf", "OFL.txt") {
    asset(shared + "fonts/" + file, read("fonts/" + file, encoding: none))
  }
  asset(shared + "style.css", read("style.css", encoding: none))
  asset(shared + "site.js", read("site.js", encoding: none))
  document("index.html", title: title, page(title, "", [
    #html.elem("div", attrs: (id: "top", class: "introduction"), if introduction != none { introduction } else {
      html.elem("h1", title)
      if description != none { html.elem("p", description) }
    })
    #body
  ]))
  context {
    let chapters = query(<tapa-api>)
    let references = query(<tapa-reference>)
    if chapters.len() > 0 or references.len() > 0 {
      document("api/index.html", title: [API reference · #title],
        page(title, "../", _overview(chapters, references), section: "overview"))
    }
    for section in references {
      let (doc, opts) = section.value
      let rules = _rules.at(section.location())
      for key in ("functions", "variables") {
        for entry in doc.at(key) {
          let single = doc
          single.functions = ()
          single.variables = ()
          single.at(key) = (entry,)
          let path = "api/" + doc.label-prefix.trim("-", at: start) + entry.name + "/index.html"
          document(path, title: [#(entry.name) · #title], page(title, "../../",
            _apply(rules, _tidy(single, rules, web-style, opts)), section: "symbol", key: path))
        }
      }
    }
    asset("examples.json", bytes(json.encode(query(<tapa-example>).map(p => p.value))))
  }
}

/// Apply this show rule to the entire manual with `#show: manual`. It enables
/// runnable `example` blocks and uses the document headings for web navigation.
///
/// Place the rule before the first heading. This guide uses only built-in
/// Typst functions, so its examples need no library import. The preview
/// shows the heading and listing. Building the guide with Tapa also
/// renders the square.
///
/// ````tapa
/// #show: manual.with(title: "Shapes", library: none)
///
/// = Drawing a square
///
/// ```example
/// #square(size: 18pt, fill: teal)
/// ```
/// ````
/// -> content
#let manual(
  /// Manual contents.
  body,
  /// Title used in the header and browser tabs.
  title: "Manual",
  /// Optional web introduction beneath the title.
  description: none,
  /// Custom web introduction replacing the default title and description.
  introduction: none,
  /// Extra inline content after the PDF link on web pages. For multiple links,
  /// use one content block, e.g. `[#link(repo)[GitHub] #link(repo + "/issues")[Issues]]`.
  /// Tapa hides this content at widths of 440px or less.
  navbar: none,
  /// CSS text or bytes loaded after the default stylesheet on every page.
  css: none,
  /// Library to import for example fences, or none for standalone examples.
  library: "lib.typ",
  /// Map file names to text or raw blocks for the default `example` blocks.
  files: (:),
) = context {
  let content = define-example("example", library: library, files: files)(body)
  if _target() == "bundle" {
    _site(title, content, description, introduction, navbar, css)
  } else { content }
}
