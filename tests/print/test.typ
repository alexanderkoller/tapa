#import "/package/lib.typ": manual, code, preview, example, api
#set page(width: 260pt, height: auto, margin: 12pt)
#show: manual.with(library: none)
= Drawing
#code(raw("#let side = 18pt", lang: "typ", block: true))
#preview(inset: 5pt, stroke: 1pt + navy)[#square(size: 18pt, fill: teal)]
#example("#square(size: side)", template: "#let side = 24pt\n// example")
#api[
  = Parameters
  The side length is a length.
]
