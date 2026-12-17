#import "/package/lib.typ": manual, example, reference
#import "@preview/tidy:0.4.3"
#show: manual.with(title: "Links")

= Stylesheets
#example("Hello", files: ("sample.html": "<link href=\"../_typdoc/style.css\">"), display: "sample.html")

= Functions
#reference(tidy.parse-module("/// Make coffee.\n/// -> content\n#let café() = [Coffee]"), show-outline: false)
