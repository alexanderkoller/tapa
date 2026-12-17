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
#let source = "#import \"paint.typ\": paint\n// begin\n#paint()\n// end"
#example(source, files: ("color.txt": "#cc2244"), preview: true)

== Blue sample
#example(source, files: ("color.txt": raw("#2244cc", lang: "txt", block: true)), display: "color.txt", preview: true)

== Listing only
#example("#let hidden = 17\n// begin\n#hidden + 1\n// end")

#api[
  = Palette reference
  Use these helpers to draw swatches.
  #reference(tidy.parse-module(read("paint.typ")), show-outline: false)
]
