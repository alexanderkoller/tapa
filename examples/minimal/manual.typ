#import "@preview/tidy:0.4.3"
#import "/package/lib.typ": reference, manual
#show: manual

= A row of tiles

```example
#for n in (1, 2, 3) { tile(size: n * 10pt) }
```

= Reference

#reference(tidy.parse-module(read("lib.typ")), show-outline: false)
