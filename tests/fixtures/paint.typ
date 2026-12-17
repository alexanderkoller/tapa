/// Draw a color swatch.
/// -> content
#let paint(
  /// Height of the swatch.
  size: 20pt,
) = {
  rect(width: 50%, height: size, fill: rgb(read("color.txt")))
  [Sample]
}
