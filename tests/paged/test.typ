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

#let template = raw("keep // example\n  // example\nend")
#let result = manual.expand-example(template, raw("α\n\n  β"))
#assert.eq(result, "keep // example\n  α\n\n    β\nend")

#context {
  let data = raw("a,b\n1,2", lang: "csv", block: true)
  let check(expected, source, lang: true) = {
    assert.eq(lang, false)
    assert.eq(source, expected)
    box(width: 50pt, height: 20pt)
  }
  let program = raw("visible")
  let expected = measure(box(width: 50pt, height: 20pt))
  assert.eq(measure(manual.example(program, files: ("x.csv": data), display: "x.csv",
    highlighter: check.with(data))), expected)
  let listing = raw("visible", lang: "txt", block: true)
  assert.eq(measure(manual.example(program, template: template, lang: "txt", highlighter: check.with(listing))), expected)
  assert.eq(measure(manual.example(program, template: template, lang: "txt", highlighter: none)), measure(listing))
  assert.eq(measure(manual.preview(inset: 12pt, stroke: none)[A]), measure(box(inset: 12pt)[A]))
}
