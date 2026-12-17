#import "/package/lib.typ": manual, code, preview, example, api
#set page(width: 260pt, height: auto, margin: 12pt)
#show: manual.with(library: none)
= Drawing
#code(raw("#let side = 18pt", lang: "typ", block: true))
#preview(inset: 5pt, stroke: 1pt + navy)[#square(size: 18pt, fill: teal)]
#example("#let side = 24pt\n// begin\n#square(size: side)\n// end")
#api[
  = Parameters
  The side length is a length.
]
