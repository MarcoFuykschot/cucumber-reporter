#import sys: inputs

#let is-html = inputs.at("is_html", default: false)
#let custom-fields = inputs.at("runinfo").at("custom_fields", default: (:))
#let cover = [
  #strong[Typst title page example]

  Gherkin feature report

  Status: #custom-fields.at("status", default: "Not specified")

  Version #custom-fields.at("version", default: "Not specified")
]

#if is-html {
  cover
} else {
  v(5cm)
  align(center)[
    #set text(size: 24pt)
    #cover
  ]
}

#pagebreak()

#heading(numbering: none, outlined: false)[Document history]

#table(
  columns: (1fr, auto, auto, 2fr),
  inset: 8pt,
  table.header(
    [*Author*], [*Version*], [*Date*], [*Changes*],
  ),
  [Example author], [0.1], [2026-11-01], [Initial draft],
  [Example reviewer], [1.0], [2026-11-15], [Reviewed and approved for publication],
)
