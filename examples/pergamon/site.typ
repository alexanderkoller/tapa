#import "/package/lib.typ": site, el
#let pkg = toml("typst.toml").package
#asset("pergamon-altar.svg", read("pergamon-altar.svg", encoding: none))
#site(
  "Pergamon",
  pdf: "manual.pdf",
  introduction: [
    #el("img", attrs: (src: "pergamon-altar.svg", alt: ""))
    #el("small", if sys.inputs.at("edition", default: "dev") == "dev" {
      "Unreleased development manual"
    } else { "Typst package manual · v" + sys.inputs.edition })
    #el("h1")[Pergamon]
    #el("p", pkg.description)
  ],
)[
  #include "content.typ"
]
