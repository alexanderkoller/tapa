#import "/package/lib.typ" as manual

// The shared manual must retain its original box and listing layout in PDF.
#context {
  let body = [Example output]
  assert.eq(measure(manual.api(body)), measure(body))
  assert.eq(measure(manual.preview(body)), measure(box(stroke: 1pt, inset: 6pt, body)))

  let code = raw("abc", lang: "typ", block: true)
  let highlight(source, lang: true) = {
    assert.eq(lang, false)
    assert.eq(source, code)
    box(inset: 10pt, source)
  }
  assert.eq(
    measure(manual.example(code, highlighter: highlight)),
    measure(highlight(code, lang: false)),
  )
}

// Ranges refer to the marker-free program, including the hidden lines.
#let program = manual.split-example("setup\n // begin\n  a\n    b\n // end\nhidden\n// begin\nc\n// end")
#assert.eq(program.main, "setup\n  a\n    b\nhidden\nc")
#assert.eq(program.excerpt, "a\n  b\n\nc")
#assert.eq(program.focus, ((2, 3), (5, 5)))
#assert.eq(manual.split-example("x // begin").excerpt, "x // begin")

#let expanded = manual.expand-example("before\n  // example\nafter", "x\n  y")
#let snippet = manual.split-example(expanded)
#assert.eq(snippet.main, "before\n  x\n    y\nafter")
#assert.eq(snippet.focus, ((2, 3),))
#assert.eq(snippet.excerpt, "x\n  y")

// Each excerpt has its own common indent. Keep blank lines and Unicode.
#let pieces = manual.split-example("  // begin\n    α\n  \n      β\n// end\nhidden\n// begin\n  🟢\n// end")
#assert.eq(pieces.main, "    α\n  \n      β\nhidden\n  🟢")
#assert.eq(pieces.focus, ((1, 3), (5, 5)))
#assert.eq(pieces.excerpt, "α\n\n  β\n\n🟢")
#let full = "  x // begin\n  y // end"
#assert.eq(manual.split-example(full), (main: full, focus: ((1, 2),), excerpt: "x // begin\ny // end"))

#let template = raw("keep // example\n  // example\nend")
#let result = manual.expand-example(template, raw("a\n\n  b"))
#assert.eq(result, "keep // example\n  // begin\n  a\n\n    b\n  // end\nend")
#assert.eq(manual.split-example(result).excerpt, "a\n\n  b")

#context {
  let data = raw("a,b\n1,2", lang: "csv", block: true)
  let check(expected, source, lang: true) = {
    assert.eq(lang, false)
    assert.eq(source, expected)
    box(width: 50pt, height: 20pt)
  }
  let program = raw("setup\n// begin\n  visible\n// end")
  let expected = measure(box(width: 50pt, height: 20pt))
  assert.eq(measure(manual.example(program, files: ("x.csv": data), display: "x.csv",
    highlighter: check.with(data))), expected)
  let listing = raw("visible", lang: "txt", block: true)
  assert.eq(measure(manual.example(program, lang: "txt", highlighter: check.with(listing))), expected)
  assert.eq(measure(manual.example(program, lang: "txt", highlighter: none)), measure(listing))
  assert.eq(measure(manual.preview(inset: 12pt, stroke: none)[A]), measure(box(inset: 12pt)[A]))
}
