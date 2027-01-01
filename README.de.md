# freemapper-core

[English version](README.md)


<!-- badges:start -->
[![Tests](https://img.shields.io/badge/Tests-1356-blue)](docs/tests.json) [![Testbudget](https://img.shields.io/badge/Testbudget-2_min-blue)](docs/tests.json) [![Zeilenabdeckung](https://img.shields.io/badge/Coverage-96.3%25-brightgreen)](docs/coverage.json) [![MSRV](https://img.shields.io/badge/MSRV-1.88-blue)](Cargo.toml) [![ADRs](https://img.shields.io/badge/ADRs-70-blue)](docs/adr/README.md) [![Hygiene](https://img.shields.io/badge/Hygiene-18-brightgreen)](scripts/check.sh) [![Lizenz](https://img.shields.io/badge/Lizenz-AGPL--3.0--or--later-blue)](LICENSE)
<!-- badges:end -->

<!-- claude-cost:start -->
[![KI-Aufwand (Claude API): 0 $](https://img.shields.io/badge/KI--Aufwand%20%28Claude%20API%29-0%20%24-8A2BE2)](docs/ai-cost/history.csv)
<!-- claude-cost:end -->

Die Entstehung der Bibliotheken ist im KI-Aufwand der Anwendungen erfasst, vor allem in freemapper und freemapper-courseplan; das Badge zählt nur Sessions, die direkt in freemapper-core gestartet wurden.

Gemeinsame Bibliotheken der freemapper-Suite. Was mehr als eine der Anwendungen braucht, steht hier einmal statt
als Kopie in jeder:

- [freemapper](https://github.com/HenryJobst/freemapper) – Karten aus offenen Daten,
- [freemapper-courseplan](https://github.com/HenryJobst/freemapper-courseplan) – Bahnlegung,
- [freemapper-print](https://github.com/HenryJobst/freemapper-print) – Druck von Karten und Bahnen.

Die Android-App [freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer) bringt die Karte aufs Tablet und zurück. Sie ist in Kotlin geschrieben und nutzt
diese Bibliotheken nicht.

## Stand

Das Projekt beginnt gerade. Enthalten sind bisher `freemapper-contract`, `freemapper-course`, `freemapper-fs`, `freemapper-georef`,
`freemapper-omap`, `freemapper-printrules`, `freemapper-render`, `freemapper-rules`, `freemapper-text`, `freemapper-update` und `freemapper-web`, die anderen Bibliotheken sind geplant:

| Bibliothek | Inhalt | kommt aus | Stand |
|---|---|---|---|
| `freemapper-text` | Programmtexte mit Fluent, Spracherkennung | freemapper-courseplan | enthalten |
| `freemapper-rules` | Regelprofile für Prüfungen, gelesen und geprüft nach einem Schema der Anwendung | freemapper-courseplan, freemapper-print | enthalten |
| `freemapper-georef` | Koordinaten und Koordinatensysteme: UTM-Projektion (Transverse Mercator) für ETRS89 und WGS84, EPSG:25828 bis 25836, NZTM2000 (EPSG:2193), Hin- und Rückrechnung, Begrenzungsrechtecke, Kachelnamen; ohne Abhängigkeiten | freemapper, freemapper-print | enthalten |
| `freemapper-fs` | Schreiben, Kopieren und Löschen im Projektordner, ohne einer Verknüpfung zu folgen | freemapper | enthalten |
| `freemapper-omap` | Kartenmodell, .omap lesen, eingebettete Symbolsätze ISSprOM 2019 und Schulkarte 2019; noch ohne Schreiben | freemapper, freemapper-print | enthalten |
| `freemapper-render` | Kartendarstellung: OOM-Symbole zeichnen, Seitenaufbau, Seitenmodell, PDF- und SVG-Ausgabe, Treffertest, eingebettete Schrift Arimo | freemapper-print | enthalten |
| `freemapper-printrules` | Druckregeln als Daten: Kartenarten, Symbolgrößentabelle je Druckmaßstab, Nordlinienabstand, Kurssymbolgrößen des Profils `iof-print` | freemapper-print | enthalten |
| `freemapper-web` | Rahmen für lokale Webseiten: Server auf 127.0.0.1 oder einer Adresse des Netzwerks mit Token im Pfad, Host- und Origin-Prüfung, Sicherheitsheader, eingebettete Dateien, Browser öffnen; die Suite-Oberfläche (gemeinsames CSS und Module unter `/{token}/suite/`, Revision, Sprache der Seitentexte, Prüfung der Seitenregeln) | freemapper, freemapper-courseplan | enthalten |
| `freemapper-contract` | Vertrag zwischen freemapper und seinen Lesern: Kartenart, Leser der Begleitdatei, reservierte Wörter, Objektklassen, Bestandsaufnahme, Vokabular und Regeln für Karte und Begleitdatei; mit dem Feature `fixtures` fünf Karten von freemapper samt Erwartungswerten für die Tests der Anwendungen | freemapper | enthalten |
| `freemapper-course` | Bahnen, .ppen und IOF-XML lesen, Einpassung in die Karte, Nummernplatzierung für eine ganze Bahn, Teilen an Kartenwechseln, Symbole der Postenbeschreibung; schreibt auch .ppen, neu oder als Patch einer vorhandenen Datei | freemapper-print, freemapper-courseplan | enthalten |
| `freemapper-update` | Selbst-Aktualisierung aus signierten Veröffentlichungen: Manifest, minisign-Prüfung mit Schlüsselliste, Versionen, Hostregel, Prüfvermerk und Modus, Tausch der Programmdatei mit Rückweg; das Netz liefern die Anwendungen über `UpdateSource` | freemapper | enthalten |

## Nutzung

Die Anwendungen binden die Bibliotheken, die sie brauchen, über Git mit fester Version ein:

```toml
freemapper-text = { git = "https://github.com/HenryJobst/freemapper-core", tag = "v0.5.1" }
freemapper-rules = { git = "https://github.com/HenryJobst/freemapper-core", tag = "v0.5.1" }
```

Wer eine Anwendung und eine Bibliothek zugleich ändert, legt freemapper-core neben die Anwendung
(`../freemapper-core`) und trägt in der `Cargo.toml` der Anwendung vorübergehend den lokalen Ordner ein:

```toml
[patch."https://github.com/HenryJobst/freemapper-core"]
freemapper-text = { path = "../freemapper-core/crates/freemapper-text" }
freemapper-rules = { path = "../freemapper-core/crates/freemapper-rules" }
```

Der Eintrag gilt nur zum Entwickeln. Vor dem Merge der Anwendung kommt er wieder heraus, nachdem die Änderung in
freemapper-core veröffentlicht ist und die Anwendung die neue Version einbindet (Entscheidung 0006).

Entscheidungen stehen in [`docs/adr/`](docs/adr/README.md), Änderungen im [Changelog](CHANGELOG.de.md).

## Lizenz

AGPL-3.0-or-later, siehe [LICENSE](LICENSE). Die Symbolsätze und Testkarten von OpenOrienteering Mapper behalten ihre eigene Lizenz, GPL-3.0 (neben ihnen aufgeführt).
