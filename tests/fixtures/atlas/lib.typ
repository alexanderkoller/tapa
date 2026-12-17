/// Draw a *calibrated* scale from a recording.
///
/// ```example
/// #scale-bar(radius: 12pt)
/// ```
/// -> content
#let scale-bar(
  /// Radius of the *outer* circle.
  /// -> length
  radius: 8pt,
  /// Identifier used when measurements are missing.
  fallback: "uncalibrated_measurement_series",
  /// Display options for the grid.
  grid: (stroke: 0.5pt + navy, spacing: 6pt, ticks: (0, 5, 10)),
  /// Reference for axis labels.
  horizontalCoordinateReferenceSystem: "local",
) = circle(radius: radius, fill: navy)
