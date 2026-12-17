#import "/package/lib.typ": manual, example, api, reference, preview
#import "@preview/tidy:0.4.3"

#let release = sys.inputs.at("edition", default: "dev") == "1.0.0"
#let accent = if release { rgb("#9b3417") } else { rgb("#185289") }
#set page(width: 520pt, height: 730pt, margin: (x: 40pt, y: 58pt),
  header: text(fill: accent)[Atlas / Field notes],
  footer: align(right, context [Sheet #counter(page).display("1 / 1", both: true)]))
#set heading(numbering: "1.1")
#show heading.where(level: 1): set text(fill: accent, size: 20pt)
#show strong: it => context {
  if target() == "html" { html.elem("mark", attrs: (class: "term"), it.body) }
  else { text(fill: accent, weight: "bold", it.body) }
}
// Keep semantic content intact while adding styling hooks.
#show "radius": it => context {
  if target() == "html" { html.elem("span", attrs: (class: "unit"), it) }
  else { it }
}
#show: manual.with(title: "Atlas", css: read("theme.css") + if release {
  ":root { --accent: #9b3417; }"
} else { ":root { --accent: #185289; }" }, introduction: [Fieldwork with *Atlas*.])

= Field notes <sec:field>
Read the *scale* before recording each point. See @details.

#example("#circle(radius: 8pt, fill: ink)", template: "#let ink = navy\n// example", preview: true)

// Exercise Typst's inline frame dimensions alongside CLI-rendered examples.
#context if target() == "html" {
  figure(preview[Short reference.])
}

#let paragraph = [Record the location, time and distance for each sample. Keep the original reading in your field notes.]
#for i in range(5) [#paragraph #parbreak()]
== Reading a *scale* <details>
A *reference* value is required.

#table(columns: 3, [Survey station], [Distance from previous station], [Instrument identifier],
  [North], [1234.56 m], [`rangefinder_2026_12_17_north`])
#for i in range(8) [#paragraph #parbreak()]
= Conversion
#for i in range(6) [#paragraph #parbreak()]

#api[
  = Instruments
  == Measuring distance
  Use *calibrated* instruments.
  #reference(tidy.parse-module(read("lib.typ")), show-outline: false)
]
