#import "/package/lib.typ": manual, define-example, reference
#import "@preview/tidy:0.4.3"
#show: manual.with(title: "Scopes")
#show: define-example("sample", template: "Outer\n  // example\nEnd")

```sample
#tile()
```

#[
  #show: define-example("sample", template: "Inner\n// example\nEnd")
  #show: define-example("example", template: "Default override\n// example")
  #show: define-example("local-only", file: "note.txt", lang: "txt", template: "#read(\"note.txt\")")
  ```sample
  #tile()
  ```
  ```local-only
  Hello
  ```
  #reference(tidy.parse-module(read("lib.typ")), show-outline: false)
]

```sample
#tile()
```

```example
#tile()
```

```local-only
Plain text
```
