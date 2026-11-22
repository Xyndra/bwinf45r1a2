#import "template.typ": conf
#import "@preview/dgs:0.0.2": *

#show: conf.with(
  title: "Aufgabe 2: Flaggenmusterung",
)
#show heading.where(level: 1): set text(size: 18pt)
#show heading.where(level: 2): set text(size: 14.5pt)
#show heading.where(level: 3): set text(size: 13pt)


= Lösungsidee

Als „Ähnlichkeit“ zweier Flaggen habe ich für diese Aufgabe als Verwechslungsgefahr interpretiert
(da ansonsten zu unklar wäre, wonach man wirklich sucht). Hierfür berechnet man für jede Flagge zwei
Werte:

== Farbähnlichkeit

Je ähnlicher die Farben zweier Flaggen sind, desto leichter ist es, diese zu Verwechseln. Um die
Ähnlichkeit zweier Farben zu berechnen. Hierfür konvertiere ich die RGB-Farben des Bildes in den
OKLAB Farbraum. In diesem Farbraum sind-Farben gemäß ihrer Ähnlichkeit angeordnet, weshalb es sich
für diese Aufgabenstellung sehr gut eignet.

#figure(grid(columns: 2, rows: 1, image("Screenshot-2026-11-22_12-19-08.png"), image("Screenshot-2026-11-22_12-19-25.png")), caption:"OKLAB Farbraum")


== Formähnlichkeit

Für die Formähnlichkeit spielen mehrere Faktoren eine Rolle.

=== Sobel

Der Hauptteil der Formähnlichkeit basiert auf einem Sobel shader. Dieser erkennt Kanten innerhalb der Flagge.

#figure(grid(columns: 2, rows: (7cm), image("Camera_obscura.jpg"), image("Camera_obscura-Sobel-Kombination.jpg")), caption:text()[#link("https://de.wikipedia.org/wiki/Sobel-Operator#Beispielbilder")[Wikipedia-Beispiel] zum Sobel shader])

Dabei wird die Textur auf 256x256 gesampelt, um sie später zu vergleichen. Auch wird diese Textur mit einem
#link("https://en.wikipedia.org/wiki/Box_blur")[seperablen Box Blur] bearbeitet, um später beim Vergleich einfach nur
die einzelnen Pixel vergleichen zu müssen.

#figure(grid(columns: 2, rows: (5cm), image("edge-vereinigte-staaten.png"), image("edge-nepal.png")), caption:"USA und Nepal’s Flaggen nach dieser Prozedur")

Dieser werden beim Vergleichen auch noch rotiert, wobei eine Rotation 0,15 von der Formähnlichkeit abzieht, wenn sie gewählt wird.

#figure(grid(columns: 3, rows: (5cm), image("edge-deutschland.png"), image("edge-belgien.png"), image("edge-belgien-rotiert.png")), caption:"Deutsche und Belgische Flaggen, wo die Belgische rotiert wird")


= Umsetzung <umsetzung>

Das Modell habe ich generell datenbank-inspiriert designt, wo jeweils Indizes als Verbindung zwischen Daten,
also Palmen-Objekten und Namen genutzt werden. Inaktive/"Tote" Palmen werden deswegen als solche makiert, anstatt
gelöscht zu werden.

Zum Parsen und Ausführen der Abfragen wird diese nach Whitespace geteilt und in umgekehrter Reihenfolge abgehandelt. Das lässt sich
logisch dadurch herleiten, das man ja eine Verbindung zu einer spezifischen Palme beschreibt, weshalb man diese Verbindung
rückwärts gehen muss, um zum Suchergebnis zu gelangen.

== Dependencies
Es gibt einige kleine Dependencies, die einfach nur zur Vereinfachung genutzt wurden (z.B. anyhow, serde) und in nahezu allen
Rust-Projekten verwendet werden (selbst in GPUI-Kit).

=== GPUI(-Kit)
Für dieses Projekt habe ich GPUI und GPUI-Kit als UI library gewählt, da es native UIs mit guter Performance und modernem
Aussehen bietet. Zudem gibt es in GPUI-Kit eine Editor-Komponente, die Syntax-Highlighting mit tree-sitter ermöglicht.

=== Tree-Sitter
Tree-Sitter ist eine Library/ein Toolkit zum entwickeln von Syntax-Highlighting für Programmiersprachen. Ich habe es in diesem
Projekt zur Verschönerung des UI verwendet, was meiner Meinung nach gut gewirkt hat. Zum Parsen ist es jedoch leider eher weniger
geeignet, weshalb ich selber einen eigenen Parser geschrieben habe.

= Werkzeuge

- Rust
- Typst
- Git VCS
- Zed Editor

== KI Nutzung

Ich habe für die Visualisierung (die sowieso nicht Teil der Aufgabenstellung war) die Modelle Muse Spark 1.2 und 1.3
verwendet. Das Tree-Sitter Grammar und den Rest der Logik (also alles, was in @quellcode angeführt wird) habe ich jedoch selber
geschrieben.

= Beispiele

Keine Beispielangaben gegeben. Für das Aussehen/die Verwendung siehe @umsetzung.

= Quellcode <quellcode>

#import "@preview/codly:1.3.0": *
#import "@preview/codly-languages:0.1.1": *
#show: codly-init.with()

#codly(languages: codly-languages)

=== grammar.js

// #raw(read("code/grammar.js"), block: true, lang: "javascript")

=== tree model lib.rs

// #raw(read("code/tree_model.rs"), block: true, lang: "rust")

=== palm query lib.rs

// #raw(read("code/palm_query.rs"), block: true, lang: "rust")
