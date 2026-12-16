#import "@preview/tidy:0.4.3"

#import "@preview/zebraw:0.5.5" as _zebraw

/// Render a standalone code block with the default paged highlighter.
/// -> content
#let code(source) = context {
  if target() == "html" { source } else { _zebraw.zebraw(source, lang: false) }
}

/// Render a manual listing using native HTML code or the PDF highlighter.
/// -> content
#let listing(highlighter, source, lang: false) = context {
  if target() == "html" { source } else { highlighter(source, lang: lang) }
}

/// Preserve Typst's paged layout inside the web edition's example figures.
/// -> content
#let preview(body, stroke: 1pt, inset: 6pt) = context {
  if target() == "html" {
    for (class, width) in (("wide", 440pt), ("narrow", 240pt)) {
      html.elem("div", attrs: (class: "preview-" + class),
        html.frame(block(width: width, inset: 3pt, body)))
    }
  } else { box(stroke: stroke, inset: inset, body) }
}

// The default variable style uses a stack, which drops its link target in HTML.
#let base = tidy.styles.default
#let web-style = (
  show-outline: base.show-outline,
  show-type: base.show-type,
  show-parameter-list: (fn, style-args: (:)) => html.elem("div", attrs: (class: "signature"), {
    raw(fn.name + "(")
    for (i, (name, info)) in fn.args.pairs().enumerate() {
      if i > 0 { [, ] }
      let arg = raw(name)
      if info.at("description", default: "") != "" {
        link(label(style-args.label-prefix + fn.name + "." + name.trim(".")), arg)
      } else { arg }
      if "types" in info { [: #info.types.join(" | ")] }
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
  show-reference: base.show-reference,
  show-example: base.show-example,
  show-function: (fn, args) => html.elem("section", attrs: (class: "function"), base.show-function(fn, args)),
  show-variable: (item, args) => html.elem("section", attrs: (class: "variable"), [
    #heading(item.name, level: args.first-heading-level + 1)
    #label(args.label-prefix + item.name)
    #if "type" in item { raw(item.type) }
    #eval(item.description, mode: "markup", scope: args.scope)
  ]),
)

// Named fences follow ordinary show-rule scope. Keep the matching stack so a
// reference can carry those same rules into its separate bundle documents.
#let _rules = state("typdoc.rules", ())

/// Move this chapter to the website’s API overview, with a page per definition.
/// The paged manual keeps the chapter in the document flow.
/// -> content
#let api(
  /// The full reference chapter, including its heading.
  body,
) = context {
  if target() == "html" {
    [#metadata(body) <typdoc-api>]
  } else { body }
}

#let _text(value) = if type(value) == str { value } else { value.text }

/// Split a runnable program into editor source, visible line ranges and a listing.
/// -> dictionary
#let split-example(
  /// Full source with optional standalone // begin and // end lines.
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

/// Show an excerpt, retaining the complete project for verification and editing.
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
  /// Request a rendered result in enhanced builds.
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
  if target() == "html" {
    let spec = (main: program.main, focus: program.focus, files: inputs, display: display, preview: key)
    [#metadata(spec) <typdoc-example>]
    let index = query(selector(<typdoc-example>).before(here())).len()
    html.elem("div", attrs: (class: "example", data-example: str(index)), {
      listing
      if preview { html.elem("div", attrs: (data-typdoc-preview: str(index))) }
    })
  } else {
    if highlighter != none { highlighter(listing, lang: false) } else { listing }
    if preview {
      let svg = sys.inputs.at("typdoc-previews", default: (:)).at(key, default: none)
      if svg != none { block(image(svg, format: "svg", width: 100%)) }
    }
  }
}

/// Insert the snippet at the sole standalone marker and preserve indentation.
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

/// Return a locally scoped show rule for a named executable code fence.
/// -> function
#let define-example(
  /// Language tag for the fence.
  name,
  /// Program with one standalone // example, or the whole program for an auxiliary file.
  template: "// example",
  /// Additional editable files.
  files: (:),
  /// Insert the snippet into this auxiliary file instead of main.typ.
  file: none,
  /// Language for highlighting the visible source.
  lang: "typ",
  /// Library imported before the template, or none for a self-contained template.
  library: auto,
  /// Include the compiled result in enhanced builds.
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

/// Enable the default example fence with the documented library in scope.
/// -> content
#let manual(
  /// Document content.
  body,
  /// Project-relative library entry point, or none to omit the import.
  library: "lib.typ",
  /// Additional files for default examples.
  files: (:),
) = define-example("example", library: library, files: files)(body)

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

/// Render Tidy documentation for the active export target.
/// -> content
#let reference(doc, ..options) = context {
  if target() == "html" {
    [#metadata((doc, options)) <typdoc-reference>]
    html.elem("div", attrs: (class: "entries"), {
      for f in doc.functions + doc.variables {
        let suffix = if f in doc.functions { "()" } else { "" }
        link(label(doc.label-prefix + f.name + suffix), raw(f.name + suffix))
      }
    })
  } else { _tidy(doc, _rules.get(), base, options) }
}

/// Create a native HTML element when rendering the website.
/// -> content
#let el(..args) = html.elem(..args)

#let _symbols(doc) = {
  for f in doc.functions + doc.variables {
    let suffix = if f in doc.functions { "()" } else { "" }
    link(label(doc.label-prefix + f.name + suffix), f.name)
  }
}

#let _versioned = sys.inputs.at("typdoc-versioned", default: false)
#let _versions() = if _versioned {
  let edition = sys.inputs.edition
  let name = if edition == "dev" { "Development" } else { "v" + edition }
  el("details", attrs: (class: "version", data-edition: edition))[
    #el("summary", attrs: (aria-label: "Documentation version: " + name), name)
    #el("section", attrs: (aria-label: "Documentation versions"))[
      #el("a", attrs: (href: "#", aria-current: "page"), name)
    ]
  ]
}

/// Wrap guide or reference content in the shared navigation and page layout.
/// -> content
#let page(title, root, pdf, body, section: "guide") = {
  // A chapter moved out of the numbered guide is referenced by its title.
  show ref: it => {
    let dest = it.element
    if dest != none and dest.func() == heading and dest.numbering == none {
      link(dest.location(), dest.body)
    } else { it }
  }
  let guide = section == "guide"
  let shared = if _versioned { root + "../_typdoc/" } else { root }
  el("link", attrs: (rel: "preload", href: shared + "fonts/LibertinusSerif-Regular.otf",
    "as": "font", type: "font/otf", crossorigin: "anonymous"))
  el("link", attrs: (rel: "stylesheet", href: shared + "style.css"))
  el("script", attrs: (defer: "", src: shared + "site.js",
    data-playground: repr(sys.inputs.at("typdoc-playground", default: false))))
  el("header")[#el("div")[
    #el("button", attrs: (id: "menu", aria-label: "Toggle navigation", aria-expanded: "false", aria-controls: "navigation"))[☰]
    #el("a", attrs: (href: root + "index.html", class: "brand"), title)
    #_versions()
    #el("a", attrs: (href: root + "index.html", class: "guide-link", aria-current: if guide { "page" } else { "false" }))[Guide]
    #context if query(<typdoc-api>).len() > 0 or query(<typdoc-reference>).len() > 0 {
      el("a", attrs: (href: root + "api/index.html", class: "api-link", aria-current: if guide { "false" } else { "page" }))[API #el("span")[reference]]
    }
    #if pdf != none { el("a", attrs: (href: root + pdf))[PDF ↗] }
  ]]
  el("div", attrs: (id: "layout", data-section: section, class: if guide { "guide" } else { "api" }))[
    #el("nav", attrs: (id: "navigation", aria-label: if guide { "Guide" } else { "API reference" }))[
      #let search = if guide { "Search sections and symbols" } else { "Search symbols" }
      #el("input", attrs: (type: "search", placeholder: if guide { "Search sections…" } else { "Search symbols…" }, aria-label: search))
      #el("div", attrs: (id: "links"))[
        #context {
          let group = none
          for item in query(<typdoc-reference>) {
            if not guide and query(<typdoc-api>).len() > 0 {
              let headings = query(heading.where(level: 2).after(<typdoc-api-start>).before(item.location()))
              if headings.len() > 0 and headings.last().location() != group {
                group = headings.last().location()
                el("div", attrs: (class: "group"), link(group, headings.last().body))
              }
            }
            _symbols(item.value.first())
          }
        }
      ]
    ]
    #el("main", body)
    #el("aside", attrs: (aria-label: if guide { "In this chapter" } else { "On this page" }))
  ]
}

#let _overview(chapters, references) = {
  if chapters.len() == 0 {
    el("h1")[API reference]
    for item in references {
      el("div", attrs: (class: "entries"), _symbols(item.value.first()))
    }
  } else {
    [#metadata(none) <typdoc-api-start>]
    for chapter in chapters {
      let body = chapter.value
      let rules = _rules.at(chapter.location())
      _rules.update(rules)
      _apply(rules, body)
      _rules.update(())
    }
  }
}

/// Publish a guide and one HTML page per Tidy definition in a Typst bundle.
/// -> content
#let site(
  /// Display name of the manual.
  title,
  /// Arbitrary Typst content, typically an included manual.
  body,
  /// Optional URL of a separately compiled manual.
  pdf: none,
  /// Optional custom introduction in place of the title and description.
  introduction: none,
  /// Optional introductory text.
  description: none,
) = {
  let shared = if _versioned { "_typdoc/" } else { "" }
  for file in ("LibertinusSerif-Regular.otf", "OFL.txt") {
    asset(shared + "fonts/" + file, read("fonts/" + file, encoding: none))
  }
  asset(shared + "style.css", read("style.css", encoding: none))
  asset(shared + "site.js", read("site.js", encoding: none))
  document("index.html", title: title, page(title, "", pdf, [
    #el("div", attrs: (id: "top"), if introduction != none { introduction } else {
      el("h1", title)
      if description != none { el("p", description) }
    })
    #body
  ]))
  context {
    let chapters = query(<typdoc-api>)
    let references = query(<typdoc-reference>)
    if chapters.len() > 0 or references.len() > 0 {
      document("api/index.html", title: [API reference · #title],
        page(title, "../", pdf, _overview(chapters, references), section: "overview"))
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
          document(path, title: [#(entry.name) · #title], page(title, "../../", pdf,
            _apply(rules, _tidy(single, rules, web-style, opts)), section: "symbol"))
        }
      }
    }
    asset("examples.json", bytes(json.encode(query(<typdoc-example>).map(p => p.value))))
  }
}
