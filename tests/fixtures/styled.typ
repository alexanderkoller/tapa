#import "/package/lib.typ": manual, example, reference, api
#import "@preview/tidy:0.4.3"

#set page(width: 420pt, height: 600pt, margin: 30pt)
#show heading: set text(fill: rgb("#ad1144"), size: 18pt)
#show strong: it => [«#it.body»]
#show: manual.with(
  title: "Studio",
  css: read("studio.css"),
  introduction: [Welcome to *Studio*],
)
#context if target() == "paged" { text(size: 24pt)[Print title] }

= Drawing <sec:draw>
A *guide*.
#example("#square(size: 20pt)", preview: true)

#api[
  = Reference
  An *overview*.
  #reference(tidy.parse-module(read("draw.typ")), show-outline: false)
]
