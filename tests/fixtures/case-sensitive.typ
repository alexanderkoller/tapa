#import "/package/lib.typ": manual, reference
#import "@preview/tidy:0.4.3"
#show: manual.with(title: "Tiles")
= Functions
#reference(tidy.parse-module("
/// Draw a small tile.
/// -> content
#let tile() = square(size: 12pt)

/// Draw a large tile.
/// -> content
#let Tile() = square(size: 24pt)
"), show-outline: false)
