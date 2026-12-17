#import "/package/lib.typ": manual, example, reference, api
#import "@preview/tidy:0.4.3"
#set page(width: 480pt, height: 640pt, margin: 20pt)
#show: manual.with(
  title: "Swatches",
  description: "Colors & sizes",
  navbar: [#link("https://example.org/repo")[GitHub ↗] #link("https://example.org/issues")[Issues]],
  css: ".introduction { color: #204060 }",
)
= Color guide
#let source = "#paint()"
#let paint = example.with(template: "#import \"paint.typ\": paint\n// example")
#paint(source, files: ("color.txt": "#cc2244"), preview: true)

== Blue sample
#paint(source, files: ("color.txt": raw("#2244cc", lang: "txt", block: true)), display: "color.txt", preview: true)

== Listing only
#example("#hidden + 1", template: "#let hidden = 17\n// example")

#api[
  = Palette reference
  Use these helpers to draw swatches.
  #reference(tidy.parse-module(read("paint.typ")), show-outline: false)
]
