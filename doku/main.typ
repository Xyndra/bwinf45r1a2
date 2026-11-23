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
OKLab Farbraum. In diesem Farbraum sind-Farben gemäß ihrer Ähnlichkeit angeordnet, weshalb es sich
für diese Aufgabenstellung sehr gut eignet.

#figure(grid(columns: 2, rows: 1, image("Screenshot-2026-11-22_12-19-08.png"), image("Screenshot-2026-11-22_12-19-25.png")), caption:"OKLab Farbraum")


== Formähnlichkeit

Für die Formähnlichkeit spielen mehrere Faktoren eine Rolle.

=== Sobel <sobel>

Der Hauptteil der Formähnlichkeit basiert auf einem Sobel shader. Dieser erkennt Kanten innerhalb der Flagge.

#figure(grid(columns: 2, rows: (7cm), image("Camera_obscura.jpg"), image("Camera_obscura-Sobel-Kombination.jpg")), caption:text()[#link("https://de.wikipedia.org/wiki/Sobel-Operator#Beispielbilder")[Wikipedia-Beispiel] zum Sobel shader])

Dabei wird die Textur auf 256x256 gesampelt, um sie später zu vergleichen. Auch wird diese Textur mit einem
#link("https://en.wikipedia.org/wiki/Box_blur")[seperablen Box Blur] bearbeitet, um später beim Vergleich einfach nur
die einzelnen Pixel vergleichen zu müssen.

#figure(grid(columns: 2, rows: (5cm), image("edge-vereinigte-staaten.png"), image("edge-nepal.png")), caption:"USA und Nepal’s Flaggen nach dieser Prozedur")

Dieser werden beim Vergleichen auch noch rotiert, wobei eine Rotation 0,15 von der Kantenähnlichkeit abzieht, wenn sie gewählt wird.

#figure(grid(columns: 3, rows: (5cm), image("edge-deutschland.png"), image("edge-belgien.png"), image("edge-belgien-rotiert.png")), caption:"Deutsche und Belgische Flaggen, wo die Belgische rotiert wird")

=== Farb-Schwerpunkt und Farb-Ausbreitung

Während der Wert aus @sobel mit 70% in das Ergebniss eingeht wird auch noch die Verteilung der Farben betrachtet.

Hierbei wird der „Schwerpunkt“ der Farbe, also der Mittelpunkt aller Pixel mit der Farbe, mithilfe vom Satz des Pythagoras verglichen.
Dieser vergleich geht mit 5% in das Ergebniss ein.

Die letzten 25% bilden sich aus der Differenz der Ausbreitung, also, wie weit die einzelnen Pixel von ihrem Schwerpunkt entfernt sind.
Dies hilft dabei, Blöcke von Farben und gestreifte Flaggen zu unterscheiden.

= Umsetzung

Der Großteil der Berechnungen läuft auf der GPU. Dies liegt daran, dass die GPU um einiges effizienter beim Verarbeiten von Bildern ist.
Hierfür habe ich u. a. die `wgpu` Library verwendet. Auch zum Auslesen der Bilder habe ich eine Library verwendet.

In der Ausgabe bedeutet eine Zeile wie die Folgende, das zwischen `Rumänien` und `Tschad` laut Algorithmus eine 98% Farbähnlichkeit und
eine 100% Formähnlichkeit besteht.

```
Rumänien <- (0.98, 1.00) -> Tschad
```

= Werkzeuge

- Rust
- Typst
- Git VCS
- Zed Editor

== KI Nutzung

Für die GPU-Integration und zur Erklärung der verwendeten Algorithmen aus dem Internet wurde DeepSeek v4.1 Flash genutzt.

= Beispiele

== Top 10:
```
Rumänien <- (0.98, 1.00) -> Tschad
Indonesien <- (0.97, 1.00) -> Monaco
Monaco <- (0.99, 0.98) -> Polen
Indonesien <- (0.97, 0.98) -> Polen
Luxemburg <- (0.95, 1.00) -> Niederlande
Luxemburg <- (0.94, 1.00) -> Ungarn
Niederlande <- (0.94, 1.00) -> Ungarn
Elfenbeinküste <- (0.98, 0.94) -> Irland
Irland <- (0.96, 0.96) -> Italien
Frankreich <- (0.92, 0.99) -> Italien
```

== 5 ähnlichste zu Deutschland:
```
Deutschland <- (0.80, 0.99) -> Estland
Deutschland <- (0.91, 0.84) -> Jemen
Armenien <- (0.84, 0.91) -> Deutschland
Belgien <- (0.98, 0.70) -> Deutschland
Bolivien <- (0.80, 0.84) -> Deutschland
```

== 5 ähnlichste zu Costa Rica:
```
Costa Rica <- (0.92, 0.95) -> Thailand
Costa Rica <- (0.95, 0.72) -> Niederlande
Costa Rica <- (0.94, 0.72) -> Luxemburg
Costa Rica <- (0.91, 0.72) -> Ungarn
Costa Rica <- (0.87, 0.72) -> Jemen
```

== 5 ähnlichste zu Peru
```
Peru <- (0.98, 0.80) -> Österreich
Nigeria <- (0.78, 0.99) -> Peru
Italien <- (0.66, 0.97) -> Peru
Frankreich <- (0.66, 0.96) -> Peru
Bahrain <- (0.98, 0.63) -> Peru
```

== 5 ähnlichste zu Nepal
```
Nepal <- (0.93, 0.64) -> Norwegen
Nepal <- (0.88, 0.62) -> Nordkorea
Kiribati <- (0.77, 0.64) -> Nepal
Nepal <- (0.84, 0.56) -> Trinidad und Tobago
Nepal <- (0.72, 0.67) -> Nordmazedonien
```

= Quellcode

#import "@preview/codly:1.3.0": *
#import "@preview/codly-languages:0.1.1": *
#show: codly-init.with()

#codly(languages: codly-languages)
