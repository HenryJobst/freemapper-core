# Änderungen

[English version](CHANGELOG.md)

Hier stehen alle wichtigen Änderungen an freemapper-core, die neueste zuerst, jeweils mit der betroffenen
Bibliothek. Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/).

## [Unveröffentlicht]

## [0.59.0] - 2027-01-01

### Neu

- `freemapper-georef`, `freemapper-contract`, `freemapper-omap`: Karten in NZTM2000 (EPSG:2193, Neuseeland). `Crs` kennt das Gitter, die CRS-Angabe wird gelesen, solche Karten bestehen die Vertragsprüfung, und der OCAD-Leser kennt ihren Gittercode 19000 (ADR 0070).

### Geändert

- `freemapper-georef`: `Crs::utm_zone` liefert `Option<u8>`, weil NZTM2000 keine UTM-Zone ist. Apps, die die Funktion aufrufen, müssen `None` behandeln.
- Englisch steht vorn: `README.md`, `CHANGELOG.md` und die übrigen Dokumente sind englisch, Deutsch steht in `X.de.md`.

## [0.58.2] - 2027-01-01

### Behoben

- `freemapper-contract`, `freemapper-omap`: Karten in UTM 35N und 36N (EPSG:25835 und 25836, Finnland, Estland, Norwegen) bestehen die Vertragsprüfung, und der OCAD-Leser kennt ihre Gittercodes 8010 und 8011 (freemapper#759).

## [0.58.1] - 2026-12-29

### Behoben

- `freemapper-update`: Unter Windows scheiterten Update und Zurücksetzen, wenn ein anderes Programm, etwa ein Virenscanner, die Programmdatei kurz offen hatte (Fehler 32). Das Umbenennen wird jetzt auch dann wiederholt.

## [0.58.0] - 2026-12-29

### Behoben

- `freemapper-web`: Halbe Anfragen können den lokalen Server nicht mehr lahmlegen. Für den Kopf einer Anfrage hat ein Gerät 15 Sekunden, und höchstens 64 Verbindungen sind gleichzeitig offen (ADR 0069).

## [0.57.0] - 2026-12-28

### Hinzugefügt

- `freemapper-web`: Eine lokale Seite kann auf einer Adresse des Netzwerks lauschen, `ServeOptions::address` nennt sie. Voreingestellt bleibt 127.0.0.1. Host- und Origin-Prüfung gelten für genau diese Adresse, 0.0.0.0 wird abgelehnt. `LocalServer::address` gibt Adresse und Port zurück (ADR 0068).

### Geändert

- `freemapper-web`: `ServeOptions` und `WebError::Bind` haben das neue Feld `address`. Wer `ServeOptions` vollständig ausschreibt, ergänzt es oder nutzt `..ServeOptions::new(csp)`.

## [0.56.0] - 2026-12-27

### Hinzugefügt

- `freemapper-course`: `course_parts` teilt eine Bahn an ihren Kartenwechseln und Kartenwenden in Teile, jeder eine gewöhnliche Bahn namens `<Bahn>-<n>`. Die Postennummern laufen weiter, Länge und Steigung sind die der ganzen Bahn. `part_count` zählt die Teile, ohne etwas zu kopieren. `read_ppen_parts` liest aus einer `.ppen`, welche Teile das Ziel zeigen und welche Sonderobjekte nur zu bestimmten Teilen gehören; `share_part_specials` ordnet die Sonderobjekte den Teilen zu, `Course::filter_name` ist der Name dafür (ADR 0067).
- `freemapper-course`: `Stop::is_numbered` sagt, ob ein Stopp eine Postennummer trägt.
- `freemapper-render`: Der Bahnaufdruck zeichnet Teile nach den Regeln von Purple Pen. Ein Posten mit Kartenwechsel am Ende eines Teils ist ein Kreis ohne Dreieck, ein eigener Wechselpunkt am Ende entfällt, und die Strecke läuft bis zu ihm. Das Ziel, das ein früherer Teil zeigt, hat weder Strecke noch Nummer; `stop_symbols` nennt es zuletzt, mit dem Index `stops.len()`. `applies` und `white_out_clips` erwarten für einen Teil `Course::filter_name` statt des Bahnnamens; bei ganzen Bahnen sind beide gleich (ADR 0067).
- `freemapper-render`: `BuildReport::orientation_overflow` nennt den Überstand der Karte im Hoch- und im Querformat, damit eine Anwendung Vorder- und Rückseite gleich ausrichten kann (ADR 0067).

### Geändert

- `freemapper-course`: `Course` hat das neue Feld `part`. Wer die Struktur vollständig ausschreibt, ergänzt `part: None` oder `..Default::default()`.
- `freemapper-render`: `BuildReport` hat das neue Feld `orientation_overflow`. Wer die Struktur vollständig ausschreibt, ergänzt `orientation_overflow: None`.

## [0.55.2] - 2026-12-26

### Behoben

- `freemapper-omap`: Sprintkarten, die freemapper als OCAD-Datei geschrieben hat, kommen vollständig an. Die belaufbare Fläche wird als Grundfläche gelesen, wie in der `.omap`. Wasserflächen, Uferlinien und befestigte Flächen fehlten, wenn ihre Symbolnummer belegt war und freemapper die nächste freie vergeben hatte; der Leser findet solche Symbole jetzt am Namen. Das gilt auch für früher geschriebene Dateien. Dateien ohne freemappers eigene Symbole werden wie bisher gelesen (ADR 0051).

## [0.55.1] - 2026-12-26

### Behoben

- `freemapper-omap`: Eine Sprintkarte, die freemapper in 1:1000 als OCAD-Datei geschrieben hat, wird mit Symbolen in Normgröße gelesen statt mit einem Viertel davon. Der Leser erkennt sie am Symbol der belaufbaren Fläche, das Schulhofkarten nicht haben. Schulhofkarten und Dateien ohne dieses Symbol werden wie bisher gelesen.

## [0.55.0] - 2026-12-24

### Hinzugefügt

- `freemapper-course`: Bahnen mit Gabelungen und Schleifen lassen sich schreiben (ADR 0066). `VariationCourse::from_graph` und `with_graph` bauen eine Bahn aus `Node::new` und `Split::new` und prüfen den Graphen wie der Leser; Bahndaten und Teilstücke haben Zugriffsmethoden und `with_*`. `write_ppen_variations` schreibt sie in eine neue Datei, `write_ppen_patch_variations` in eine vorhandene: Postenpunkte, deren Knoten eine Kennung der Basisbahn nennen, behalten sie, neue bekommen Kennungen nach der größten, nicht mehr genannte entfallen.

### Geändert

- `freemapper-course`: `AssignedIds` hat das Feld `variation_courses`, und `VariationCourse` kennt die Längenangabe der Bahn (`length_m`). Wer `AssignedIds` mit einem Struct-Literal baut, ergänzt das Feld.

## [0.54.0] - 2026-12-24

### Hinzugefügt

- `freemapper-course`: `VariationCourse::nodes()` und `splits()` geben den Graphen einer Bahn mit Gabelungen und Schleifen frei, dazu die jetzt öffentlichen Typen `variation::Node`, `Split` und `SplitKind`. Der Graph ist nur lesbar; geschrieben wird er noch nicht.

## [0.53.0] - 2026-12-24

### Hinzugefügt

- `freemapper-course`: `read_ppen_descriptions` liest die Texte der Postenbeschreibung aus einer `.ppen`: die Darstellung je Bahn (Symbole, Text oder beides), eigene Texte und Textzeilen der Posten, Textzeilen einzelner Besuche und eigene Symboltexte. `VariationCourse::visits` nennt zu jedem Posten einer Variante den Besuch, zu dem diese Zeilen gehören (ADR 0065).
- `freemapper-course`: `description_symbols::control_text` und `directive_text` bilden aus den Symbolen einen Satz auf Deutsch oder Englisch, nach den Regeln von Purple Pen und mit den eigenen Symboltexten der Datei. `custom_symbol_text` liefert den Text für die Legende (ADR 0065).

### Behoben

- `freemapper-course`: Eigene Symboltexte in der alten Form einer `.ppen` behalten bei Symbolen der Spalte E (8.x) den Bezug zum Objekt: Der Leser ergänzt den Platzhalter `{0}`, wie Purple Pen es tut (ADR 0065).

## [0.52.0] - 2026-12-24

### Hinzugefügt

- `freemapper-render`: `overprint::overprint_with_course_look` zeichnet fette und umrandete Postennummern, einen Punkt in der Mitte jedes Postenkreises sowie größere oder kleinere Kartenausgabepunkte und Sperrkreuze, wie es die Darstellungseinstellungen einer Bahndatei verlangen (`CourseLook`). `stop_symbols_with_look` und `number_size_styled` messen genauso. Die bisherigen Funktionen zeichnen wie zuvor (ADR 0064).
- `freemapper-course`: `read_ppen_with_appearance` liest Bahnen, Stile und Darstellungseinstellungen, ohne an Lochmustern oder langen eigenen Texten zu scheitern. Eine ungültige Einstellung kommt als eigener Fehler zurück, die Bahnen bleiben lesbar (ADR 0064).

### Geändert

- `freemapper-render`: Die Kreuze einer verbotenen Strecke haben immer 0,35 mm Linienbreite (mal Bahnfaktor), wie in Purple Pen. Vorher nahmen sie `line_width_mm`. Mit den Regelprofilen ändert sich nichts, denn dort sind es ebenfalls 0,35 mm.

## [0.51.0] - 2026-12-23

### Hinzugefügt

- `freemapper-render`: `overprint::overprint_with_looks` zeichnet Sonderobjekte wie Purple Pen: Linien, Rechtecke, Ellipsen und Texte mit Farbe, Breite, Linienart, Eckenradius, Schriftschnitt und Größe aus der Bahndatei, dazu Passermarke, optionale Querungsstelle, temporäres Bauwerk und Bild. `overprint` und `overprint_styled` zeichnen wie bisher (ADR 0063).
- `freemapper-render`: `Overprint::own` (Formen in eigener Farbe und Bilder) und `Overprint::tinted` (Formen in einem Anteil der Bahnfarbe).

### Behoben

- `freemapper-render`: Eine Kurve, deren Länge keine endliche Zahl ist, wird nicht mehr in 65.536 Punkte zerlegt.

### Geändert

- Bruch: Ein Struct-Literal von `Overprint`, das alle Felder nennt, braucht `..Overprint::default()`.

## [0.50.0] - 2026-12-23

### Hinzugefügt

- `freemapper-course`: `Control::map_issue` und `Control::is_map_issue` sagen, dass ein Start eine Kartenausgabe ist und wo auf der Pflichtstrecke zum Start sie liegt. Die Strecke ab einer Kartenausgabe behält in `Leg::flag_part` den Punkt in ihrer Mitte (`map-issue-middle`), und der Schreiber schreibt ihn (ADR 0062).
- `freemapper-render`: Die Bahnüberdruckung zeichnet die Kartenausgabe wie Purple Pen als Querstrich statt als zweites Startdreieck, auch in der Mitte einer Strecke. Eine Score-Bahn zeigt die Pflichtstrecke von der Kartenausgabe zum Start. `overprint::flagged_lines` gibt die gestrichelten Teile der Strecken.

### Geändert

- Bruch: Ein Struct-Literal von `Control` nennt `map_issue: None`.

## [0.49.0] - 2026-12-22

### Hinzugefügt

- `freemapper-georef`: `Crs::Utm35` (EPSG:25835, Finnland; ETRS-TM35FIN ist dieselbe Projektion) und `Crs::Utm36`. `Crs::for_position` wählt sie nie: es bleibt bei den Zonen 28 bis 34, damit Karten an der Ostgrenze Polens ihre Zone behalten. Ein Adapter für Finnland nennt seine Zone selbst.

## [0.48.0] - 2026-12-20

### Hinzugefügt

- `freemapper-contract`: `Sport` (`foot`, `mtbo`) und der Vertragsschlüssel `sport` der Begleitdatei (`Sidecar::sport`, `SidecarSport`). Ohne den Schlüssel ist die Karte eine Fuß-OL-Karte; ein unbekannter Name ist keine Sportart und kein Fehler (ADR 0061).

## [0.47.1] - 2026-12-18

### Geändert

- `freemapper-course`: Der Handler für Anfangselemente des `.ppen`-Lesers ist in kleinere Methoden aufgeteilt. Der Komplexitäts-Gate war bei v0.47.0 rot. Das Verhalten ändert sich nicht.

## [0.47.0] - 2026-12-18

### Hinzugefügt

- `freemapper-course`: `Special::Rectangle` und `Special::Ellipse` (zwei Ecken, die Darstellung einer Linie, beim Rechteck ein Eckenradius). Leser, Schreiber und Patch behandeln sie wie die übrigen Sonderobjekte (ADR 0059). `freemapper-render` zeichnet beide als geschlossene Linie.
- `freemapper-course`: `PpenExtras` mit `read_ppen_full`, `write_ppen_full` und `write_ppen_patch_full` für die Zusatzdaten einer `.ppen`-Datei: Ereigniseinstellungen (Darstellung der Bahnen, Sprache und Farbe der Beschreibungen, Stempelkarte, eigene Symboltexte), Stanzbild, Beschreibungstext und Textzeilen von Posten und Bahnabschnitten sowie die Kartenausgabe (ADR 0060). Ohne Zusatzdaten schreiben die neuen Funktionen dieselben Bytes wie die `_styled`-Funktionen.

### Geändert

- Bruch: Ein erschöpfendes `match` auf `Special` braucht zwei weitere Zweige, `Rectangle` und `Ellipse`.

## [0.46.0] - 2026-12-15

### Hinzugefügt

- `freemapper-course`: `Course::score_column` (`ScoreColumn`: `A`, `B`, `H`, `None`) hält Purple Pens `options/@score-column`, die Spalte der Beschreibung, in der die Punkte einer Score-Bahn stehen. Der `.ppen`-Leser füllt es, Schreiber und Patch schreiben es nur, wenn es nicht `A` ist (ADR 0058). `Course` und `CourseKind` haben `Default`.
- `freemapper-render`: `overprint::ScoreLabelStyle`, `labels_styled` und `overprint_styled` schreiben die Nummer eines Score-Postens als `33-5` oder `33(5)`; `labels` und `overprint` bleiben unverändert.

### Geändert

- Bruch: Ein Struct-Literal von `Course` nennt `score_column` oder endet mit `..Default::default()`.

## [0.45.0] - 2026-12-15

### Hinzugefügt

- `freemapper-render`: Die Bahnüberdruckung zeichnet eine teilweise ausgeflaggte Strecke (`Leg::flag_part`, `beginning-part` oder `end-part`): der geflaggte Teil gestrichelt wie eine Pflichtstrecke, der Rest als durchgezogene Linie (ADR 0057). Der Kartenwechselpunkt in der Streckenmitte wird noch nicht gezeichnet.

## [0.44.0] - 2026-12-15

### Hinzugefügt

- `freemapper-course`: `Stop::points` hält die Punkte einer Kontrolle in einer Punktelauf-Bahn (Purple Pen `course-control/@points`). Der `.ppen`-Leser füllt das Feld, Schreiber und Patch schreiben es nur, wenn es gesetzt ist (ADR 0056). `Stop` leitet `Default` ab.

### Geändert

- `freemapper-course`: `Stop` hat das neue Feld `points`. Ein Programm, das `Stop` als Struct-Literal baut, nennt es oder schreibt `..Stop::default()`. `read_ppen` gibt die Notiz `course-control:points` nicht mehr aus.

## [0.43.0] - 2026-12-14

### Hinzugefügt

- `freemapper-web`: der Signage-Look als zuschaltbare Schicht (ADR 0055). `suite/suite-signage.css` und `suite/icons/*.svg` werden unter `/{token}/suite/` ausgeliefert. Alle Regeln gelten nur mit `class="frame signage"` am `<body>`; ohne die Klasse bleibt jede Seite wie bisher, auch `suite.css`, die Token-Namen und das Blau. Mit der Klasse bekommen Rahmen, Bedienelemente, Baum, Dialoge und Hinweise den flachen Look mit orangem Akzent und Piktogrammen, hell und dunkel.

## [0.42.0] - 2026-12-14

### Hinzugefügt

- `freemapper-course`: `Special::RegistrationMark`, `OptionalCrossing`, `TemporaryConstruction`, `Image` und `Descriptions` werden gelesen und geschrieben, neu und als Patch; der Leser meldet sie nicht mehr als unbekannt (ADR 0054).
- `freemapper-course`: `SpecialStyles` mit `TextStyle`, `LineAppearance`, `LineKind` und `SpecialColor` hält Schrift, Rahmen und Farbe eines Textes und das Aussehen einer Linie. `read_ppen_styled`, `write_ppen_styled` und `write_ppen_patch_styled` lesen und schreiben sie.
- `freemapper-course`: Ein Text als Sonderobjekt lässt sich schreiben, neu und als Patch.
- `freemapper-render`: `overprint::white_out_clips`, `WhiteOutClips` und `MAX_WHITE_OUTS` bilden die Masken der Abdeckflächen einer Bahn. Der Aufrufer hängt sie an `RenderedPage::map_clips`; `overprint` selbst zeichnet für eine Abdeckfläche weiterhin nichts.

### Geändert

- `freemapper-course`: `Special` hat fünf Varianten mehr. Ein Programm, das es vollständig mit `match` abdeckt, braucht für jede einen Zweig. `Special::Text` und `Special::Line` behalten ihre Felder.
- `freemapper-course`: `read_ppen` gibt das Beschreibungsfeld als `Special::Descriptions` zurück und meldet `special:descriptions ignored (layout decides)` nicht mehr; Passermarke, optionale Querung, temporäre Anlage und Bild erzeugen ebenfalls keine `UnknownElement`-Notiz mehr. `rectangle` und `ellipse` werden weiter gemeldet.

## [0.41.1] - 2026-12-09

### Geändert

- Der Workspace pinnt Serde auf 1.0.230, weil 1.0.229 zurückgezogen wurde.

## [0.41.0] - 2026-12-07

### Hinzugefügt

- `freemapper-georef`: `Crs::Utm28` für ETRS89 / UTM Zone 28N (EPSG:25828), die Kanarischen Inseln. `Crs::for_position` wählt Zone 28 westlich von 12° W; Galicien und Portugal bleiben in Zone 29 (Entscheidung 0053).
- `freemapper-omap`: `read_ocd` liest den OCAD-Gitter-Code 63001 als EPSG:25828.
- `freemapper-contract`: Die Regel `CrsKnown` nimmt auch EPSG:25828 an.

### Geändert

- `freemapper-georef`: `Crs` hat mit `Utm28` eine Variante mehr. Ein Programm, das `Crs` vollständig abgleicht (in freemapper die Tabelle der OCAD-Gitter-Codes), braucht einen Zweig für `Utm28`; für OCAD ist das der Code 63001.

## [0.40.0] - 2026-12-07

### Hinzugefügt

- `freemapper-contract`: `MapKind::scale_range` (Sprint 1:500 bis 1:8000, Wald 1:5000 bis 1:25000, Schulhof nur 1:1000), `MapKind::is_usual_scale` und `MapKind::symbol_enlargement` (Basismaßstab geteilt durch Zeichenmaßstab, zwischen 1,0 und der neuen Konstante `MAX_SYMBOL_ENLARGEMENT` von 4,0; beim Schulhof 1,0).

### Geändert

- `freemapper-printrules`: `standard_enlargement` und `symbol_factor` nehmen jeden ganzzahligen Maßstab im Bereich der Kartenart (`MapKind::scale_range`), auch ohne Zeile in der Maßstabstabelle; die Vergrößerung kommt dann aus `MapKind::symbol_enlargement`. `is_standard` bleibt für solche Maßstäbe `false`. Der Text von `ScaleError` nennt den Bereich (`1:500 bis 1:8000`) statt der Tabellenmaßstäbe. `course_symbols` (`RuleSet::course_factor`) vergrößert die Kurssymbole für einen Maßstab ohne Zeile im Bereich der Kartenart ebenfalls nach `MapKind::symbol_enlargement`; außerhalb des Bereichs bleibt es bei 1,0.
- `freemapper-contract`: `drawing_scales` heißt weiter so, bedeutet aber die üblichen Maßstäbe; für Sprint sind das jetzt 1:3000, 1:4000 und 1:5000. Die Regel `ScaleAllowed` prüft gegen `scale_range`: jeder ganzzahlige Maßstab im Bereich der Kartenart ist erlaubt, Sprint 1:3000 nun auch. Wer `drawing_scales` als Liste der erlaubten Maßstäbe las, nimmt dafür `scale_range`.

### Behoben

- `freemapper-omap`: Eine `.ocd` mit einer Maßstabszahl unter 4000 (etwa 1:3000) liest `read_ocd` jetzt mit ISSprOM-Symbolen, die um den Faktor 4000 durch Maßstabszahl vergrößert sind (höchstens 4), so wie freemapper eine Sprintkarte in diesem Maßstab schreibt. Bisher kamen die Symbole in Originalgröße an, und freemapper-print druckte eine von freemapper geschriebene `.ocd` in 1:3000 mit Symbolen in 75 % der Normgröße, in 1:2000 in 50 %. Für 1:4000, 1:5000 und größere Maßstabszahlen, für den Schulkartensatz und für 1:1000 bleibt alles wie bisher: In 1:1000 schreibt freemapper Schulhofkarten, und eine Schulhofkarte ohne Symbol, das nur der Schulkartensatz kennt, liest sich als ISSprOM. Neu sind `SymbolSet::issprom_2019_enlarged` und `symbol_set::issprom_enlargement`; die Formel ist dieselbe wie in `MapKind::symbol_enlargement`, ein Test im Vertrags-Crate hält beide gleich (Entscheidung 0051).

## [0.39.0] - 2026-12-07

### Sicherheit

- `freemapper-update`: `serde_json` 1.0.157 statt 1.0.154 (RUSTSEC-2026-0649: ein `RawValue` aus einer `Map` wurde nicht als JSON geprüft). `freemapper-update` liest `RawValue` nicht aus einer `Map`; das Update hält `cargo deny` grün. Die Version ist jünger als zwei Wochen; ADR 0052 erlaubt das für Sicherheitsfixes. Ein Programm, das dieses Release einbindet, bekommt 1.0.157 auch für sein eigenes `serde_json` und braucht in seiner Altersregel dieselbe Ausnahme.

## [0.38.0] - 2026-12-06

### Hinzugefügt

- `freemapper-omap`: `read_map_file` liest neben `.omap` und `.xmap` auch OCAD-Dateien (`.ocd`, Dateiformat 12 und neuer). Die Entscheidung fällt anhand der ersten Bytes (`0x0CAD`), nie anhand der Endung; eine `.omap` mit der Endung `.ocd` und umgekehrt werden also beide gelesen. Bytes, die keins von beidem sind, behalten die bisherigen Meldungen. `ocd::read_ocd` und `ocd::is_ocd` sind öffentlich. Die Symbole werden über ihre OCAD-Nummer auf die eingebetteten Sätze ISSprOM 2019 oder Schulkarte 2019 abgebildet; die Farben stammen aus dem Satz, nicht aus der Datei. Der Leser lehnt eine Datei unter Version 12 ab, außerdem eine beschädigte Datei (jeder Offset, jede Anzahl und jede Kette wird geprüft, und sich überlappende Indexblöcke werden abgelehnt), eine Datei ohne brauchbaren Maßstabseintrag und eine Datei, in der kein Objekt auf ein Symbol passt, und nennt dann die gesehenen Nummern (die ersten 20). Eine Waldkarte (ISOM) wird nicht als solche erkannt: ihre Nummern werden gegen ISSprOM gehalten, Objekte, deren Nummern zufällig passen, erscheinen also mit Sprint-Symbolen, ohne dass ein Hinweis das sagt. Gedrehte Flächenmuster, Lücken in Doppellinien und Kartennotizen werden nicht gelesen. Eine Symbolnummer ab 999000 wird nie abgebildet, weil der Schreiber von freemapper sie für Symbole vergibt, die er nicht nummerieren kann (Entscheidung 0051). Eine `.ocd` und die `.omap`, aus der sie geschrieben wurde, ergeben keine byte-gleichen Darstellungen: Der Schreiber rundet den OCAD-Ursprung auf ganze Meter, OCAD kennt keinen kombinierten Maßstabsfaktor, die Farbtabellen unterscheiden sich, und die Begehbarkeitsfläche fehlt. Die Tests in Core vergleichen Gitterpositionen mit einer Toleranz von 0,012 mm auf dem Papier, und eine App, die die Darstellungen beider vergleicht, tut dasselbe (Entscheidung 0051).
- `freemapper-omap`: `MapDocument::import_notes` listet auf, was ein Import ausgelassen hat, mit den stabilen Codes `ocd_symbol_unmapped`, `ocd_mostly_unmapped`, `ocd_object_unsupported`, `ocd_template_ignored`, `ocd_hidden_ignored`, `ocd_objects_cut` und `ocd_sheet_objects_ignored` (`ImportNote`, `ImportSeverity`; die Codes sind Konstanten in `ocd`). Jeder Hinweis nennt die Symbolnummern und eine Objektzahl; die Nummern sind die rohen OCAD-Werte, es kommen also auch 0 und negative Nummern vor (-2 Grafik, -3 Bild). `ocd_sheet_objects_ignored` (Info) betrifft die Objekte der Randsymbole 990 bis 994 von freemapper (Begehbarkeitsfläche, Titel, Texte, Maßstabsleiste); der Leser erkennt sie an Nummer, Objektart und Symbolname und zählt sie nicht als nicht abgebildet. Die Begehbarkeitsfläche liest er nicht ein, eine von freemapper geschriebene `.ocd` druckt also ohne sie. Bei `.omap` und `.xmap` ist die Liste leer.

### Geändert

- `freemapper-omap`: `MapDocument` hat das neue öffentliche Feld `import_notes`; wer es mit einem Struct-Literal baut, schreibt `import_notes: Vec::new()`. `ImportNote` und `ImportSeverity` sind `#[non_exhaustive]`: einen `ImportNote` baut nur diese Bibliothek selbst, und `ImportSeverity` wird mit einem Platzhalterzweig ausgewertet.

## [0.37.0] - 2026-12-05

### Hinzugefügt

- `freemapper-course`: `Course::load` (`options/@load`), `Course::hide_from_reports` (`options/@hide-from-reports`) und `Course::first_control_number` (`first/@control-number`) sowie `Leg::flag_part` (`LegFlagPart`, `LegFlagKind`) für eine Strecke, die Purple Pen nur teilweise abflaggt (`beginning-part`, `end-part`, `map-issue-middle`, mit ihrem Punkt). `read_ppen` liest sie, `write_ppen` schreibt sie in der Attributreihenfolge von Purple Pen, und `write_ppen_patch` ändert nur, was von der Basisdatei abweicht, und lässt alle anderen Bytes stehen. Purple Pen lehnt einen Flaggenpunkt ab, der kein Knickpunkt der Strecke ist; der Schreiber lässt so eine Teilflagge weg und meldet `WriteNote::PartialFlaggingDropped`. IOF-XML hat für diese Werte keinen Platz. `freemapper-render`: Der Overprint nummeriert die Posten einer normalen Bahn ab `first_control_number` (Entscheidung 0050).

### Geändert

- `freemapper-course`: `Course` und `Leg` haben neue öffentliche Felder; wer sie mit Struct-Literalen baut, nennt `load: None`, `hide_from_reports: false`, `first_control_number: 1` und `flag_part: None`. `read_ppen` lehnt eine erste Postennummer unter 1 ab und meldet `course:control-number` nicht mehr; `leg flagging <Art>` meldet es nur noch bei unbekannter Art oder einer Teilflagge ohne Punkt. Ein Patch entfernt die Flagge einer Strecke, deren Modell kein `flag_part` hat; vorher ließ er eine Teilflagge unberührt (Entscheidung 0050).

## [0.36.0] - 2026-12-05

### Hinzugefügt

- `freemapper-course`: `read_ppen_with_variations` liest zusätzlich die Gabeln und Schleifen einer Purple-Pen-Bahn als `VariationCourse`, mit `RefusedCourse` und `VariationError` für Bahnen, die er nicht lesen kann. `VariationCourse` zählt die Varianten ohne Aufzählung (`count`), gibt Variantencodes nach Purple Pens Regel (`codes`, `first_codes`, `variation_path`) und macht aus einem Code mit `expand` eine gewöhnliche Bahn `<Bahn> <Code>`. Dazu `share_specials` und `variation_name` (Entscheidung 0049).
- `freemapper-course`: `read_team_assignments` liest die Staffelzuordnung (`TeamAssignments`) aus dem IOF-XML-3.0-Export von Purple Pen; `codes_by_family` gibt je Bahnfamilie die Variantencodes in der Reihenfolge der Zeilen. Staffelstrecken ohne Bahnfamilie bleiben in `TeamAssignments::legs`; wer sie braucht, ordnet sie über `<Bahn> <Code>` selbst zu (Entscheidung 0049).
- `freemapper-course`: `Course::points`, `Special::points` und `CourseEvent::points` zählen die Punkte, die das Ausgabebudget eines Lesevorgangs rechnet. `RefusedCourse` hat wie die lesbaren Bahnen `index` und `print_scale_hint`. `Shape` benennt die Gestalt in `VariationError::Unverified`; `VariationError` und `CodeError` sind `#[non_exhaustive]`. Eine Schleife am Bahnanfang lehnt der Leser ab, weil kein Purple-Pen-Beispiel sie zeigt (Entscheidung 0049).

### Geändert

- `freemapper-course`: `read_ppen` meldet für ein `<variation-naming>`-Element auf Bahnebene keinen `UnknownElement`-Hinweis mehr. Das ist die einzige Verhaltensänderung; alle anderen Bahnen und Hinweise bleiben gleich (Entscheidung 0049).

## [0.35.0]

### Hinzugefügt

- `freemapper-georef` und `freemapper-contract` unterstützen ETRS89 / UTM 29N, 30N und 31N für Karten in Großbritannien (ADR 0048).

## [0.34.0] - 2026-11-28

### Hinzugefügt

- `freemapper-render`: `Paper` hat neben `A4` und `A3` auch `A6`, `A5` und `A2`; `size_mm` liefert ihre Maße hochkant. Eine Seite in anderer Größe nimmt weiter `PageSpec::page_mm` (Entscheidung 0047).

### Geändert

- `freemapper-render`: Code, der `Paper` ohne Platzhalter-Zweig auswertet, muss die drei neuen Werte behandeln; keine App tut das heute.

## [0.33.0] - 2026-11-27

### Hinzugefügt

- `freemapper-contract`: reservierte Wörter für Papierrahmen in `tags`: die Quelle `paper-frame`, die Schlüssel `freemapper:paper` (`A6` bis `A2`) und `freemapper:orientation` (`landscape`, `portrait`) und die Datei `templates/paper-frame.omap`. Die Regel `NoPaperFrameInMap` in `check` sorgt dafür, dass die Vorlage nie als Karte durchgeht. `check_paper_frames` prüft die Vorlage selbst: nur Rahmen, beide Tags mit erlaubtem Wert, geschlossene Linie, Georeferenzierung der Karte. Ein fünftes Fixture `paper-frames` mit einem Rahmen A4 hoch und einem A5 quer. `Fixture::paper_frame_omap` und `Expected::paper_frames` geben die Werte, die ein Leser finden muss, und `write_into` legt die Vorlage dorthin, wo ein Projektordner sie hat (Entscheidung 0046).

### Geändert

- `freemapper-contract`: `Rule`, `Fixture` und `Expected` haben neue Varianten und Felder. Code, der jede `Rule` aufzählt oder ein `Fixture` oder `Expected` selbst baut, muss sie ergänzen; keine App tut das bisher.
- Das Mutations-Gate baut mit allen Features (`.cargo/mutants.toml`), wie der Testlauf. Ohne sie blieb Code hinter einem Feature wie `fixtures` ungetestet (Entscheidung 0046).

## [0.32.0] - 2026-11-22

### Hinzugefügt

- `freemapper-render`: `fonts::PageFonts` und `fonts::FontObjects` sind öffentlich. Eine App, die ihre PDF-Seite selbst schreibt, kann so die Arimo-Teilmenge einbetten und Buchstaben wie ł, č oder ř zeigen (Entscheidung 0045). Die PDFs des Cores bleiben gleich.
- Entscheidung 0044 hält fest, was der Betrieb der Tests und des Mutations-Gates gezeigt hat: Exit-Codes von `mutants`, ein Test, der den Zahlenwert einer geänderten Rechnung festlegt, die Reihenfolge `tests --fix` vor `badges.sh`, kein Mutationslauf über den ganzen Workspace als Gate und keine Mutationsläufe neben Zeitmessungen.

## [0.31.2] - 2026-11-20

### Behoben

- `freemapper-render`: Der Erfrischungspunkt (Becher) erzeugte NaN-Koordinaten, wenn sein Maß nicht größer war als die Linienbreite. Er schrumpft jetzt auf einen Punkt in der Mitte.

### Hinzugefügt

- Zwei Badges in den READMEs: die Zahl der Tests und das Testbudget (2 min). `docs/tests.json` hält beides; `scripts/check.sh tests` zählt die `#[test]` im Quelltext und scheitert bei Abweichung (`tests --fix` schreibt neu), und der Linux-Testlauf in der CI scheitert, wenn er das Budget überschreitet (Entscheidung 0043).
- `scripts/check.sh architecture` scheitert, wenn ein Crate von einem Geschwister-Crate abhängt, das seine Zeile in der Schichtentabelle nicht nennt, oder ein Drittanbieter-Crate nutzt, das einem anderen Crate gehört (Web-Stack, PDF- und Schriftstack, Update-Archive und -Hashes, Lokalisierung); ein neues Crate muss einer Schicht zugeordnet werden (Entscheidung 0042).

## [0.31.1] - 2026-11-20

### Behoben

- `freemapper-omap`: Die Ansicht `no-north-lines` (und `brown-only`) ließ die Nordlinien auf der Karte stehen, weil sie den Code `601` mit den Codes `601.1` bis `601.4` der Symbole verglich. Sie nimmt jetzt die ganze Familie, 601 mit seinen Unternummern.

## [0.31.0] - 2026-11-20

### Hinzugefügt

- CI mutiert die Rust-Zeilen, die ein Branch ändert (`cargo-mutants --in-diff`, Job `mutants`), und scheitert, wenn kein Test einen Mutanten fängt; ein Job `hack` prüft jede Kombination der Features; `scripts/check.sh complexity` scheitert oberhalb der kognitiven Komplexität 33 (`clippy.toml`). Kein SBOM: der Kern liefert nur Bibliotheken aus (Entscheidung 0040).
- `freemapper-omap`: ein Property-Test mit `proptest` für `View::parse` und seine kanonische Form (Entscheidung 0040).
- `freemapper-georef`: `Crs::Utm34` (EPSG:25834), `Crs::for_position` (die Zone nach Längengrad: 32, 33 oder 34) und `Pl1992`, das polnische Landesraster EPSG:2180 als Quellraster mit `forward` (Entscheidung 0041).

### Geändert

- Der Job `check` führt die Tests mit `cargo-nextest` aus, 14 s statt 101 s, und die Doctests mit `cargo test --doc` (Entscheidung 0040).

## [0.30.1] - 2026-11-20

### Hinzugefügt

- `freemapper-omap`: `View::file_token()` ist die kanonische Form als Dateiname (`no:505,506` wird `no-505_506`), damit freemapper und freemapper-print gleich benennen.
- `freemapper-omap`: `SymbolColours::from_xml(colors_xml, symbols_xml)` liest die Farben der Symbole auch aus den Textfragmenten eines Symbolsatzes, für Programme mit eigenem Satz-Typ (ADR 0039).

## [0.30.0] - 2026-11-20

### Hinzugefügt

- `freemapper-omap`: Das Modul `view` wählt aus einer fertigen Karte, was eine Ansicht behält (ADR 0039): die Voreinstellungen `no-paths`, `brown-only` und `no-north-lines`, die Listen `no:<Codes>` und `only:<Codes>`, kombiniert mit `+`. `View::parse` meldet Fehler als Daten, `View::keeps` antwortet auch für Codes ohne Objekt, `View::keeps_frame` erkennt den Rahmen der Karte, `SymbolColours` liest die Farben der Symbole aus dem Symbolsatz.
- Die READMEs tragen Badges für Zeilenabdeckung, MSRV, ADRs, Zahl der Prüfungen und Lizenz. `scripts/badges.sh` schreibt sie aus den Daten im Repository, und die Prüfung scheitert, wenn sie veralten (Nachtrag zu ADR 0038).

### Geändert

- Der Coverage-Job nennt den Messwert in jeder Ausgabe und erkennt auch eine `docs/coverage.json`, die noch nicht versioniert ist; vorher blieb beides unsichtbar.

## [0.29.1] - 2026-11-19

### Hinzugefügt

- `scripts/check.sh` bündelt die Gates für die Lizenzzeile, die Rechtschreibung der englischen Doku, interne Links, Geheimnisse in der Historie, ungenutzte Abhängigkeiten, Action-Pins, den ADR-Index, das Changelog-Paar, rustdoc ohne Warnungen, die Zeilenabdeckung und die MSRV (ADR 0038). Jede Rust-Datei trägt die Zeile `// SPDX-License-Identifier: AGPL-3.0-or-later`.

### Geändert

- `default-features = false` für `freemapper-contract` steht jetzt am Workspace-Eintrag statt an der Abhängigkeit von `freemapper-printrules`. Der Bau bleibt gleich, aber das Manifest liest wieder mit Cargo vor 1.99, also bleibt die MSRV bei 1.88; ein CI-Job prüft sie mit 1.88.0.
- freemapper-printrules: die ungenutzte Abhängigkeit `serde` entfällt.
- Die Zeilenabdeckung wird gemessen: 92,4 %. `docs/coverage.json` hält den Messwert, die Schwelle steht bei 90,0 %; ein Lauf darunter scheitert.

## [0.29.0] - 2026-11-15

### Geändert

- freemapper-render: liest die eingebetteten Arimo-Schnitte mit `skrifa` 0.49.0 statt mit dem nicht mehr gepflegten `ttf-parser` (RUSTSEC-2026-0192, ADR 0037). Die Funktionen von `fonts` bleiben, jede Golden-Datei ist unverändert. Die Ausnahme für die Sicherheitsmeldung verlässt `deny.toml`. Ein Programm, das selbst von `ttf-parser` abhängt, ersetzt es für sich.

### Hinzugefügt

- CI: `cargo deny check` (`deny.toml`) prüft bei jedem Push Lizenzen, Sicherheitsmeldungen, Verbote und Quellen der Abhängigkeiten (ADR 0036). `ttf-parser` (RUSTSEC-2026-0192, nicht mehr gepflegt) wird ignoriert, bis ein Ersatz entschieden ist.

## [0.28.0] - 2026-11-15

### Geändert

- Lizenz: Jede Crate steht unter AGPL-3.0-or-later statt GPL-3.0-or-later (ADR 0035). Wer eine geänderte Version als Netzwerkdienst betreibt, muss ihren Quelltext anbieten. Die Symbolsätze und Testkarten von OpenOrienteering Mapper behalten GPL-3.0. Veröffentlichungen bis 0.27.0 bleiben GPL-3.0-or-later.

## [0.27.0] - 2026-11-14

### Hinzugefügt

- freemapper-course: `read_iof_xml` liest das Datum (`Event/StartTime/Date`) und den Veranstalter (`Event/Organiser/Name`) in `CourseSource::event_date` und `CourseSource::organiser` (Entscheidung 0034). Die Felder sind Text, wie die Datei sie schreibt; der Purple-Pen-Leser setzt beide auf `None`. Wer `CourseSource` von Hand baut, ergänzt die zwei Felder.

## [0.26.0] - 2026-11-13

### Hinzugefügt

- freemapper-render: Der kompakte Pfadschreiber der PDF-Ausgabe ist öffentlich, als `pdf_path` (Entscheidung 0033), damit ihn der eigene PDF-Schreiber von freemapper nutzen kann. `pdf_path::write_path(content, rings, closed, paint)` schreibt die Ringe eines Pfads in einen `pdf_writer::Content` (pdf-writer 0.15.0), in Seitenpunkten mit y nach oben, als `(f32, f32)`, auf 1/1000 Punkt gerundet. Am Ende steht der Operator, den `Paint` nennt: `FillNonZero`, `FillEvenOdd`, `Stroke`, `ClipNonZero` oder `ClipEvenOdd`. Eine kleine Fläche oder Linie steht zwischen `q`, einer Verschiebung zu ihrem ersten Punkt, und `Q`, das die Funktion selbst schließt; Farbe und Linienart setzt der Aufrufer vorher. Eine Koordinate, die keine endliche Zahl ist, ergibt `NotFinite`, und nichts wird geschrieben. `STEPS_PER_PT`, `SMALL_MM` und `MIN_RELATIVE_POINTS` sind öffentlich. `write_pdf` schreibt seine Pfade mit demselben Code; seine PDFs bleiben Byte für Byte gleich.

## [0.25.0] - 2026-11-13

### Hinzugefügt

- freemapper-contract: Die Begleitdatei kann die Äquidistanz der Höhenlinien nennen, als Tabelle `[contours]` mit `interval_m` (Entscheidung 0018). freemapper schreibt sie nur, wenn sie nicht die der Kartenart ist, etwa 2,5 m bei einer Waldkarte in flachem Gelände. `Sidecar::contour_interval_m` gibt sie in Metern, sonst `None`, dann gilt die Äquidistanz der Kartenart. Ein Wert, der keine positive Zahl ist, zählt als nicht da. `CONTRACT_KEYS` hat dafür fünf statt vier Schlüssel; `Sidecar` hat das Feld `contour_interval_mm`.

## [0.24.0] - 2026-11-13

### Geändert

- freemapper-render: `write_pdf` und `MultiPagePdf::add_page` schreiben Pfade kompakt (Entscheidung 0032). Pfadkoordinaten werden auf 1/1000 Punkt gerundet. Eine kleine Fläche oder Linie, vier Punkte oder mehr in einem Quadrat von 7 mm wie der Punkt eines Punktsymbols oder ein Postenkreis, wird relativ zu ihrem ersten Punkt geschrieben; wiederholte Symbole ergeben so dieselben Zahlen, und deflate speichert sie einmal. Die 13 Beispielblätter von freemapper-print aus den Sprintkarten Gleisdreieck und Rummelsburg schrumpfen um 76 bis 82 %, zusammen von 25,8 MB auf 5,37 MB; Trainingsblatt A von 2,6 MB auf 533 KB. Große Seiten werden in etwa einem Drittel der Zeit geschrieben. Das PDF enthält weiter jeden Punkt; an die Linienzüge angepasste Bézierkurven wurden gemessen und weggelassen, weil sie nur 8 % mehr sparten und poppler kleine Punkte als Rauten zeichnete. Direkt mit 150 dpi in poppler gerastert, weichen 66 von 41 Millionen Pixeln der 13 Blätter um mehr als 32 von 255 Stufen ab, dort, wo eine dünne Schraffurlinie eine Pixelspalte weiter landet. Texte, Bilder, `RenderedPage` und die SVG-Ausgabe bleiben gleich. Am Code der Anwendungen ändert sich nichts; wer PDFs mit eingecheckten vergleicht, schreibt sie neu.

## [0.23.0] - 2026-11-13

### Geändert

- freemapper-contract: Die Kartenart `forest` hat Zeichenmaßstäbe, 1:7500, 1:10 000 und 1:15 000 (ISOM 2017-2), und freemapper schreibt sie damit (`is_written_by_freemapper`). Ein Leser nimmt Waldkarten in diesen Maßstäben jetzt an; vorher meldete `check` sie als unbekannte Art. Für freemapper-print und freemapper-courseplan ändert sich am Code nichts.

## [0.22.0] - 2026-11-12

### Geändert

- freemapper-render: `write_pdf` und `MultiPagePdf::add_page` schreiben Kartenobjekte und Bahnaufdruck nicht mehr ins PDF, wenn sie ganz außerhalb des sichtbaren Rahmens liegen (Entscheidung 0031). Blätter, deren Rahmen nur einen Teil der Karte zeigt, werden dadurch kleiner. Die Beispielblätter von freemapper-print aus einer Sprintkarte von 1,4 MB in 1:4000 schrumpfen um 15 bis 30 %, von 3,6 oder 3,7 MB auf 2,6 bis 3,2 MB; ein Blatt, das nur eine Ecke der Karte zeigt, von 252 KB auf 38 KB. Gerastert gleichen die PDFs den bisherigen Pixel für Pixel (pdftoppm, 6 bis 300 dpi), die Bytes ändern sich. Ob eine Form ins PDF kommt, entscheidet ihr Farbbereich: ihre Punkte mit halber Linienbreite, Gehrungsspitzen, eckigen Linienenden und Glyphenumrissen, dazu 5 mm Spielraum, weil die Kantenglättung am Rahmen auch Formen knapp außerhalb in die Randpixel mischt. `RenderedPage`, `BuildReport` und die Treffer bleiben gleich. Fehlende Glyphen und Zahlen, die ein PDF nicht fassen kann, werden auch für ausgelassene Formen gemeldet. Die SVG-Ausgabe lässt nach derselben Regel aus und behält dadurch am Rand der Ansicht einige Formen mehr. Am Code der Anwendungen ändert sich nichts; wer PDFs mit eingecheckten vergleicht, schreibt sie neu.

## [0.21.1] - 2026-11-11

### Hinzugefügt

- freemapper-web: `suite.css` hat den Farbwert `--on-accent` für Text auf einer mit `--accent` gefüllten Fläche (hell `#ffffff`, dunkel `#1c1c1e`) und die Klasse `button.primary` für die Hauptaktion einer Ansicht (Entscheidung 0030, Nachtrag).

## [0.21.0] - 2026-11-11

### Hinzugefügt

- freemapper-web: die Suite-Oberfläche (Entscheidung 0030). `serve` liefert unter `/{token}/suite/` fünf gemeinsame Dateien aus, hinter denselben Prüfungen und Headern wie die Routen der Anwendung: `suite.css` mit den Farbwerten hell und dunkel (Akzent `#0b6bcb`, dunkel `#6cb0ff`) und den Grundelementen, dazu die Module `api.js`, `texts.js`, `status.js` und `tree.js` aus dem Editor von freemapper-courseplan. Ein anderer Name unter `suite/` ergibt 404. `revision` berechnet die Revision einer Datei (FNV-1a 64, 16 Hexziffern), `REVISION_HEADER` ist `x-freemapper-revision`. `stale` antwortet 409 mit `{ "error", "revision" }`, `refused` 422 mit einem Satz als Text. `texts_language` nimmt für die Seitentexte die festgelegte Sprache, sonst `de` oder `en` aus `Accept-Language` nach q-Wert, sonst Englisch. Mit dem Feature `page-rules` prüft `check_page_rules` die Dateien einer Seite auf eingebettete Skripte, Inline-Handler, `javascript:`-Adressen, Quellen aus dem Netz und die Größe; `suite_assets` liefert die Suite-Dateien für diese Prüfung.

## [0.20.0] - 2026-11-11

### Hinzugefügt

- freemapper-render: `PageSpec::page_mm` setzt eine Seite beliebiger Größe von 10 mm bis 5080 mm je Seite statt A4 oder A3 (Entscheidung 0029). Eine Größe außerhalb dieses Bereichs ist `BuildError::PageSize`; es wird nichts begrenzt. `BuildReport::source_objects` gibt jeder Objektnummer, die ein Treffer trägt, ihre Position in der Karte; sie weicht von der Nummer ab, sobald ein Objekt übersprungen wird.

## [0.19.0] - 2026-11-11

### Geändert

- freemapper-printrules: `scale::MapKind` ist jetzt der Typ aus `freemapper-contract` (Entscheidung 0028), ein Typ für die ganze Suite. `MapKind::allowed_scales()` und `MapKind::proposed_contour_interval_m()` werden zu den Funktionen `scale::allowed_scales(kind)` und `scale::proposed_contour_interval_m(kind)`. Ein Test prüft, dass jeder Maßstab, in dem freemapper zeichnet, in der Tabelle des Profils steht.

## [0.18.0] - 2026-11-11

### Hinzugefügt

- freemapper-contract: gemeinsame Typen für die drei Anwendungen (Entscheidung 0027, Stufe 4 des Vertragstests). `MapKind` ist die eine Definition der Kartenart (`sprint`, `schoolyard`, `forest`) mit `name`, `from_name`, `base_scale` und `drawing_scales`, den Maßstäben, in denen freemapper eine Kartenart schreibt. `Sidecar::parse` und `Sidecar::next_to` lesen die Vertragsschlüssel der `freemapper.toml`; eine unbekannte Kartenart kommt als `SidecarKind::Unknown` mit ihrem Namen zurück und ist kein Fehler. `ObjectClass::of` ordnet die Tags eines Objekts einer Objektklasse zu. Das Modul `tags` enthält die reservierten Wörter: Tag-Schlüssel, Quellen, die Rolle `scale-bar`, die Namen der beiden Kartenteile, den Dateinamen der Begleitdatei und ihre Vertragsschlüssel.

### Geändert

- freemapper-contract: Bestandsaufnahme, Vokabular und Regeln liegen hinter dem Feature `check`, das standardmäßig an ist; `fixtures` schaltet es ein. Mit `default-features = false` enthält die Bibliothek nur die gemeinsamen Typen und braucht `freemapper-omap` nicht. Die Regel `ScaleAllowed` liest die Maßstäbe aus `MapKind::drawing_scales`. Eine Zahl in der Begleitdatei, die nicht in `u32` passt, etwa ein negativer Maßstab, gilt als fehlend.

## [0.17.0] - 2026-11-11

### Hinzugefügt

- freemapper-update: neue Bibliothek für die Selbst-Aktualisierung der Anwendungen aus signierten Veröffentlichungen (Entscheidung 0026). Sie enthält das Manifest, die minisign-Prüfung gegen eine Schlüsselliste, Versionen, die Hostregel `check_url`, Prüfvermerk und Modus, den Tausch der laufenden Programmdatei mit Rückweg und Aufräumen sowie `install` mit Prüfung vor dem Tausch. Eine Installationssperre mit dem Kennzeichen ihres Halters hält zwei Installationen auseinander; wer sie nach 15 Minuten an eine zweite verliert, bricht vor dem Tausch ab. Das Ergebnis einer Prüfung nennt Version, Veröffentlichungsdatum, Link zu den Versionshinweisen und Downloadgröße. `ProcessRunner::new(app.name)` erwartet bei `--version` den Namen der Anwendung, auch wenn die Programmdatei umbenannt wurde. Netzzugriff hat sie nicht: die Anwendungen liefern ihn über `UpdateSource`. Die Testschlüssel unter `tests/keys` nimmt kein Release an.

## [0.16.1] - 2026-11-11

### Geändert

- freemapper-course: Die gemeinsamen Platzierungsfälle (`tests/fixtures/placement/cases.toml`) gehen jetzt von der Nummernbox aus, die der Renderer zeichnet: 0,8083747 × Höhe je Ziffer (die Arimo-Schrittweite, in freemapper-render per Test geprüft) statt 0,6 × Höhe. Die Erwartungswerte von `numbers_avoid_each_other` und `mixed_course_4` ändern sich. `place_course_numbers` selbst bleibt gleich; es bekommt die Boxgröße vom Aufrufer.

## [0.16.0] - 2026-11-11

### Hinzugefügt

- freemapper-printrules: die Druckregeln aus freemapper-print, im Verhalten unverändert (Entscheidung 0025): das Profil `iof-print`, der Regelsatz, die Kartenarten und die Symbolgrößentabelle je Druckmaßstab. `scale::course_symbols(kind, print_scale)` liefert die Kurssymbolgrößen und den Kursfaktor für `freemapper_render::overprint::overprint`. Mit dem Feature `test-support` sind `rules::load_for_tests` und `rules::embedded_text` öffentlich.

## [0.15.0] - 2026-11-11

### Hinzugefügt

- freemapper-render: die Kursüberdruckung aus freemapper-print, im Verhalten unverändert (Entscheidung 0024). `overprint::overprint` zeichnet einen Kurs (Start, Posten, Ziel, Wechselpunkte, Strecken, Sonderobjekte, Postennummern) als unteres und oberes Purpur einer `RenderedPage`, in der Größe, die der Aufrufer vorgibt; `overprint::on_map` ordnet die untere Ebene zwischen den Kartenfarben ein. `CourseSymbolSizes` zieht mit um. Die Bibliothek hängt jetzt von `freemapper-course` ab.

## [0.14.1] - 2026-11-11

### Behoben

- freemapper-render: Bézier-Kurven werden pro Pfad nur noch bis zu einer Obergrenze von einer Million Stützpunkten geglättet. Eine Kurve kann bis zu 65.536 Punkte brauchen, eine manipulierte Karte also die Arbeit eines Seitenaufbaus vervielfachen, bevor das Seitenbudget greift. Ist die Grenze erreicht, werden die übrigen Kurven des Pfads zu je einer Sehne. Normale Karten bleiben unverändert.

## [0.14.0] - 2026-11-11

### Hinzugefügt

- freemapper-course: `description_symbols::ids(standard)` zählt alle Symbol-IDs eines Beschreibungsstandards auf, in der Reihenfolge der Datei und jede einmal. `symbol_kind` nennt dazu die Spalte.

## [0.13.0] - 2026-11-11

### Hinzugefügt

- freemapper-render: der Seitenaufbau aus freemapper-print, unverändert im Verhalten (Entscheidung 0023). `build::build_page` macht aus einer `MapDocument` die `RenderedPage`, die auch das PDF bekommt, und einen `BuildReport` mit den Seitenfeldern des `PrintReport` von freemapper-print unter denselben Namen. `PageSpec` nimmt Symbolfaktor und Geometriefaktor als Zahlen; die Maßstabsregeln (Kartenart, erlaubte Maßstäbe, Faktoren) bleiben in print. Mit dem Seitenaufbau ziehen `Paper`, `Orientation`, `PAGE_MARGIN_MM`, `MAX_UNITS_PER_PAGE`, `frame_box`, die Tags `SHEET_TAG`, `SCALE_BAR_TAG`, `BASE_TAG`, der Kartenteil `BASE_PART` und `is_sheet_object`, `is_base_object`, `is_north_line` um. `build_page_within` nimmt ein anderes Seitenbudget, für Tests. Die Bibliothek hängt jetzt von `serde` ab.

## [0.12.0] - 2026-11-11

### Hinzugefügt

- freemapper-render: SVG-Ausgabe für die Editoren im Browser (Entscheidung 0022). `svg::write_svg` schreibt eine `RenderedPage` als SVG, in derselben Reihenfolge wie das PDF, mit Abdeckungen als Clip-Pfade und dem Bahnaufdruck mit `mix-blend-mode:multiply`. Die viewBox ist in Seitenmillimetern; `SvgView` wählt den Ausschnitt und die Pixel je Millimeter, Formen außerhalb fallen weg. Texte sind Glyphenumrisse aus Arimo, Bilder PNG-Daten-URIs, Farben werden mit r = 255 · (1 − c) · (1 − k) von CMYK nach sRGB umgerechnet. Eine Seite über `svg::MAX_UNITS` ergibt `SvgError::TooLarge`.
- freemapper-render: `RenderedPage::mapping` liefert die Seitenabbildung `PageMapping` zwischen Karte (mm beim Druckmaßstab) und Seite (mm). `RenderedPage::hits_at` nennt die Kartenobjekte unter einem Punkt der Seite, das oberste zuerst, und beachtet Clip-Rechteck, Abdeckungen und Füllregeln (Entscheidung 0022).
- freemapper-contract: Ändert sich die Bibliothek oder freemapper-omap, führt die CI jetzt die Vertragstests (`contract_*`) von freemapper-print und freemapper-courseplan gegen den neuen Stand aus (Entscheidung 0022). Ein roter Lauf heißt, dass die Änderung einen Leser bricht; dann lernt erst der Leser die neue Form, danach wird core veröffentlicht.

## [0.11.0] - 2026-11-11

### Hinzugefügt

- freemapper-web: neue Bibliothek mit dem Rahmen für lokale Webseiten (Entscheidung 0020), verallgemeinert aus der Gebietsauswahl von freemapper. `serve` bindet 127.0.0.1 (Port 0 wählt einen freien), setzt ein zufälliges 128-Bit-Token vor die Routen der Anwendung und schützt sie: bedient werden nur die Hosts `127.0.0.1:PORT` und `localhost:PORT`, ein gesendeter `Origin` muss die Seite selbst sein, und jede Antwort trägt `Cache-Control: no-store` (außer der Handler setzt eigenen), die Content-Security-Policy der Anwendung, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer` und `X-Content-Type-Options: nosniff`. Mit `ServeOptions::strict_post` braucht eine Anfrage, die etwas ändert, zusätzlich einen `Origin` und den Inhaltstyp `application/json` oder `application/octet-stream`. `embedded` liefert rust-embed-Dateien, `open_browser` startet den Browser, `LocalServer::shutdown` und `finished` beenden den Server und warten darauf.

## [0.10.0] - 2026-11-10

### Geändert

- freemapper-contract: `Expected::title` ist jetzt `Option<String>`, weil Karten von freemapper 0.9.0 keinen Titel in der Begleitdatei haben. Lesertests vergleichen mit `expected.title.as_deref()`. `Expected::map_kind` kann `unknown` sein; ein Lesertest, der die Kartenart nachschlägt, muss diesen Fall behandeln. Neu ist `Expected::breaks` mit den Regeln, gegen die ein Fixture absichtlich verstößt.

### Hinzugefügt

- freemapper-contract: zwei Fixtures für die Leser (Entscheidung 0018, Nachtrag). `legacy-0.9.0-scale-bar` ist eine Karte von freemapper 0.9.0 mit dem alten Tag an der Maßstabsleiste und ohne Titel. `future-kind` hat eine Kartenart, einen Schlüssel und eine Rolle, die kein Leser kennt. `fixtures/README.md` nennt die Herkunft jedes Fixtures.

## [0.9.0] - 2026-11-10

### Hinzugefügt

- freemapper-render: neue Bibliothek mit der Darstellung aus freemapper-print, unverändert im Verhalten übernommen (Entscheidung 0019). Sie zeichnet OOM-Symbole in das Seitenmodell (`page`), schreibt PDF (`pdf`) und bringt die Schrift Arimo mit ihren Textmaßen mit (`fonts`). Einzige Abhängigkeit aus der Suite ist freemapper-omap. Das Feature `test-support` macht `pdf::content_of`, `draw::work_units` und `draw::BUDGET_SLACK` für die Tests der Anwendungen zugänglich. Der Seitenbau (`print.rs`) bleibt vorerst in freemapper-print.

## [0.8.0] - 2026-11-10

### Hinzugefügt

- freemapper-contract: neue Bibliothek mit dem Vertrag zwischen freemapper und seinen Lesern freemapper-print und freemapper-courseplan (Entscheidung 0018). `census` zählt die Objekte einer Karte je Objektklasse (Randobjekte, Grundfläche, Nordlinien, Karteninhalt) und liefert die Rahmen von Karteninhalt und Randobjekten. `Vocabulary::of` sammelt die Wörter von Karte und Begleitdatei, `check` prüft zwölf Regeln für die Ausgabe von freemapper. Karte und Begleitdatei gehen als Text hinein, kein Typ von freemapper-omap steht in der Schnittstelle.
- freemapper-contract: Das Feature `fixtures` bettet zwei Karten ein, die freemapper 0.9.2 geschrieben hat, `schoolyard-1000` und `sprint-4000`. Jede bringt `expected.toml` und `vocabulary.toml` mit. Eine Anwendung trägt die Bibliothek unter `[dev-dependencies]` mit diesem Feature ein. `Fixture::write_into` legt Karte und Begleitdatei in einen Ordner, `Fixture::expected` nennt, was ein Leser daraus ableiten muss.

## [0.7.0] - 2026-11-10

### Hinzugefügt

- freemapper-course: `MapGrid` (Feature `fit`) rechnet zwischen Kartenposition (mm, x rechts, y unten) und Breite/Länge um: `MapGrid::of(&MapGeoref)`, `latlon_of`, `map_mm_of`. Die Einpassung nutzt dieselbe Umrechnung.

## [0.6.1] - 2026-11-10

### Behoben

- freemapper-course: `placement::candidate` wickelt Richtungen über 360° vor dem Runden um und nicht danach. Neu platzierte Richtungen tragen kein Rundungsrauschen mehr (102,4 statt 102,39999999999998).

## [0.6.0] - 2026-11-10

### Hinzugefügt

- freemapper-course: `placement::place_course_numbers` platziert alle Nummern einer Bahn in Laufreihenfolge. Die
  Suche stammt aus `auto_place` von freemapper-courseplan (dort die Entscheidungen 0030 bis 0032). Gehaltene
  Nummern (`NumberStop::kept`) bleiben, wo sie sind, und die anderen weichen ihnen aus. Jede gesetzte Nummer
  ist Hindernis für die folgenden, Kreise und Strecken der Bahn zählen als Bahnaufdruck. Die Kartenhindernisse
  kommen einmal je Bahn in ein Raster. Dazu kommen `CourseNumbers`, `NumberStop`, `NO_LEGS_DIRECTION_DEG`
  (45 Grad an einem Posten ohne Strecken), `Rect::UNBOUNDED` und `GapRange::strictest`. Letzteres fasst
  mehrere `number_gap`-Regeln zusammen, mit dem größten Minimum und dem kleinsten Maximum. Die bisherigen
  Einträge von `placement` bleiben, wie sie sind. Entscheidung 0016.
- freemapper-course: Das Modul `description_symbols` enthält die Symbole der IOF-Postenbeschreibung mit
  Zeichnung sowie deutschem und englischem Text aus Purple Pens `symbols.xml` (BSD-Lizenz). Es stammt aus
  freemapper-print (dort `describe::symbols`), die Datei liegt unverändert in `data/`. Gegenüber dort gibt es
  `TextLang` statt `SheetLang`, `symbol_kind` (die Spalte, in die ein Symbol gehört) und `exists`. Dazu bildet
  das Modul zwischen Purple-Pen-Kennungen und IOF-2024-Nummern ab. `iof_2024` ist die Vorwärtsabbildung von
  courseplan. `ppen_symbol` und `ppen_columns` gehen zurück und liefern nur Kennungen, die der Standard hat und
  die Purple Pen in dieser Spalte anbietet. Sie tauschen die Himmelsrichtungs- und Diagonalformen von 0.1 und
  0.2 und schreiben schlichtes 9.1 und 9.3 als `high` mit Hinweis. Symbole, die eine 2004-Datei nicht kennt
  (2.10, 15.6, 5.23 und 5.24 von 2024), weisen sie ab. `single` setzen sie in Spalte F (`10.1single`).
  "Zwischen" (12.14) behält D und E und bekommt das schlichte `11.15`. Entscheidung 0017.

## [0.5.2] - 2026-11-10

### Hinzugefügt

- freemapper-georef: `TransverseMercator::inverse` rechnet Rechts- und Hochwert in Breite und Länge zurück, für jede UTM-Zone, beide Halbkugeln und jedes Ellipsoid (Krüger-Reihe bis n^6). Hin und zurück weicht es um weniger als 1e-9 Grad (etwa 0,1 mm) ab.

### Geändert

- freemapper-georef: `Crs::inverse` nutzt die neue Rückrechnung statt der Newton-Schleife über `forward`. Die Ergebnisse ändern sich um weniger als 1e-9 Grad; Punkte weit außerhalb der Zone liefern weiter `None`.

## [0.5.1] - 2026-11-10

### Geändert

- freemapper-course: Die Einpassung nutzt die UTM-Umrechnung aus freemapper-georef; das private Modul `tm` entfällt. Die Ergebnisse bleiben gleich.

## [0.5.0] - 2026-11-10

### Hinzugefügt

- freemapper-georef: neue Bibliothek (Entscheidung 0015). `Crs`, `LatLon`, `ProjectedPoint`, `BoundingBox` und
  `TileId` aus freemapper, unverändert in Namen, Verhalten und Tests. Dazu `tm` mit der einzigen UTM-Rechnung
  der Suite: Krüger-Reihe bis n^6 auf jedem Ellipsoid mit Konvergenz und Maßstab, `utm_from_crs` für
  EPSG-Codes und PROJ-Texte. `Crs::utm_zone` und `Crs::transverse_mercator` verbinden beide. freemapper-course
  bleibt unverändert; freemapper-print stellt `fit` auf diese Bibliothek um und löscht dann sein `tm`.

## [0.4.2] - 2026-11-10

### Behoben

- freemapper-course: Purple Pen 4.0 lud eine `.ppen` des Schreibers und stürzte gleich danach ab, weil das
  Ziel kein Beschreibungssymbol hatte. Purple Pen öffnet nach dem Laden die Ansicht aller Posten und schlägt
  dort für jedes Ziel, jede Querungsstelle und jeden Kartenausgabepunkt das Symbol nach. Fehlt es, wirft
  `SymbolDB` eine `ArgumentNullException`. `write_ppen` schreibt jetzt für ein Ziel ohne Symbol `14.3`, für
  eine Querungsstelle `13.3` und für einen Kartenausgabepunkt `13.6`, also die Symbole, die Purple Pen
  einem neuen Posten gibt. Ein Symbol aus dem Ereignis bleibt immer stehen. `write_ppen_patch` behält das
  Symbol der Basisdatei, wenn das Ereignis keines nennt, und ergänzt das fehlende Symbol auch bei Posten, die
  das Ereignis nicht erwähnt. Eine mit 0.4.1 geschriebene Datei öffnet Purple Pen also nach dem nächsten
  Patch wieder. Der Schreiber lehnt außerdem ab, woran Purple Pen nach dem Laden scheitert: ein Zielsymbol
  außer `14.1` bis `14.3`, an einer Querungsstelle ein anderes Symbol als `13.3` und `13.4`, am
  Kartenausgabepunkt ein anderes als `13.6` und ein Kombinationssymbol wie `10.1` in Spalte C oder G. Der
  Test gegen Purple Pens
  Lader prüft jetzt auch die Symbole gegen Purple Pens Symboltabelle, je Spalte und Beschreibungsstandard,
  und ob alle Verweise zwischen Posten, Bahnposten, Teilstrecken, Bahnen und Sonderobjekten auflösen.

## [0.4.1] - 2026-11-10

### Behoben

- freemapper-course: Purple Pen 4.0 lehnte eine `.ppen` des Schreibers ab, sobald ein Kurs Steigung, Länge
  oder Druckmaßstab hatte. Dem `<options>` des Kurses fehlte `description-kind`, und Purple Pen liest dieses
  Attribut ohne Vorgabewert. `write_ppen` schreibt es jetzt in jedes `<options>`, mit `symbols` wie Purple
  Pen für einen neuen Kurs. `write_ppen_patch` behält den Wert der Basisdatei und ergänzt ihn, wo er fehlt,
  auch wenn am Kurs sonst nichts geändert ist. Eine mit 0.4.0 geschriebene Datei lädt Purple Pen also nach dem
  nächsten Patch wieder. Ein neuer Test prüft die Ausgabe des Schreibers gegen die Attribute, Kindelemente
  und Werte, ohne die `EventDB.Load` von Purple Pen eine Datei ablehnt.

## [0.4.0] - 2026-11-10

### Geändert

- freemapper-course: Jede Variante von `Special` hat ein neues erstes Feld `id: Option<u32>` und
  `CourseSource` das Feld `item_scaling: Option<ItemScaling>`. Anwendungen, die `Special`-Varianten oder
  `CourseSource` aufbauen oder ohne `..` zerlegen, ergänzen `id: None` und `item_scaling: None`; wer
  `Special` mit `..` zerlegt, ändert nichts. Für freemapper-print heißt das: Literale bekommen `id: None` und
  `item_scaling: None`. Der Leser lehnt außerdem eine `special-object/@id` mit ungültiger Entität jetzt ab, wo
  er sie früher übersah. Die Bibliothek geht deshalb auf 0.4.0.

### Hinzugefügt

- freemapper-course: `Special::id` liefert die ID aus `special-object/@id` der `.ppen` (`None` bei einer ID
  außerhalb von `u32`), `Special::courses` den Bahnfilter. `ItemScaling` (bisher intern im Leser) ist
  öffentlich, `CourseSource::item_scaling` hält die Einstellung der Datei (`None` bei IOF-XML), und
  `course_obj_ratio` rechnet den Bahnobjektfaktor aus Skalierung, Karten- und Druckmaßstab aus. Der Leser
  nutzt dieselbe Funktion. Das braucht der `.ppen`-Schreiber von freemapper-courseplan.
- freemapper-course: `write_ppen` schreibt eine Veranstaltung als neue `.ppen`-Datei, so formatiert, wie
  Purple Pen sie schreibt (Modul `ppen::write`). `ScratchOptions` legt die Karte (`PpenMap`), Karten- und
  Beschreibungsstandard (`MapStandard`, `DescriptionStandard`), die Sprache der Beschreibungen und das
  Zeilenende (`LineEnding`, Vorgabe CRLF wie Purple Pen unter Windows) fest. Das Ergebnis `Written` enthält den
  Dateitext, die ID jedes Objekts (`AssignedIds`) und Hinweise (`WriteNote`). Objekte behalten ihre IDs; eine
  fehlende oder doppelte ID wird zur größten ID ihrer Art plus eins. Der Schreiber prüft die Veranstaltung
  zuerst gegen die Grenzen des Lesers und lehnt mit `PpenWriteError` ab, was Purple Pen nicht speichern kann,
  etwa zwei Bahnen, die dieselbe Strecke verschieden zeichnen. Entscheidung 0014.
- freemapper-course: `write_ppen_patch` schreibt eine Veranstaltung in eine vorhandene `.ppen`, die
  Basisdatei. Der Patch ordnet Posten und Bahnen über Code oder Namen zu. Die IDs der Veranstaltung nutzt er
  nur, wenn `PatchOptions::ids_from_base` sagt, dass sie aus dieser Basisdatei stammen, wie bei der Datei, mit
  der eine Bahnplanung verknüpft ist; dann bleibt eine umbenannte Bahn oder ein Posten mit neuem Code dasselbe
  Objekt. Als Vorgabe übergeht er jede ID, damit eine Veranstaltung aus einer anderen Datei keine Objekte über
  zufällig gleiche IDs übernimmt. Ein Objekt ohne geänderte Felder behält seine Bytes, ein Patch mit der
  Veranstaltung, die der Leser aus einer Datei gelesen hat, ergibt also genau diese Datei. Geänderte Felder
  schreibt er neu, Attribute und Elemente, die der Schreiber nicht kennt, bleiben stehen. Gelöscht wird nur,
  was `Deletions` in `PatchOptions` per ID nennt; `Written::kept` listet die Objekte der Basisdatei, die die
  Veranstaltung nicht erwähnt. Eine Strecke oder Kreislücken, die auch eine Bahn außerhalb der Veranstaltung
  zeichnet, ändert der Patch nicht, er lehnt ab. Eine Teilabflaggung, deren Punkt kein Knickpunkt der Strecke
  mehr ist, entfällt und steht als `WriteNote::PartialFlaggingDropped` im Ergebnis. Bekannte Grenzen: Die
  Zweige einer behaltenen Gabelungsbahn prüft der Patch nicht, Übergänge bekommen immer die Ausrichtung 0, und
  `options` entfällt ohne Druckmaßstab, Höhenmeter und Länge. Entscheidung 0014.

## [0.3.0] - 2026-11-10

### Hinzugefügt

- freemapper-omap: Kartenmodell und Leser für Karten von OpenOrienteering Mapper (`.omap`, `.xmap`) mit den
  eingebetteten Symbolsätzen ISSprOM 2019 und Schulkarte 2019 und den Randsymbolen 991–994. Übernommen aus
  freemapper-print (Commit `918cec2`) mit gleichen Pfaden, gleichem Verhalten und gleichen `OmapError`-Texten,
  samt der Verschachtelungsgrenze `MAX_XML_DEPTH`. Neu öffentlich sind `too_deep`, `symbol_set::attribute`
  und `SymbolSet::without_codes`, weil der Renderer und die Tests von freemapper-print sie brauchen.
  Entscheidung 0012.
- freemapper-course: Bahnmodell, Leser für Purple Pen (`.ppen`) und IOF-XML 3.0, Einpassung einer Bahndatei in
  die Karte und Platzierung der Postennummern. Übernommen aus freemapper-print (Commit `918cec2`, Module
  `course/` und `placement/`) mit gleichen Pfaden, gleichem Verhalten, gleichen Lesegrenzen und gleichen
  `CourseError`- und `FitError`-Texten. Neu sind `Control::id` und `Course::id` mit den IDs aus der `.ppen`
  (`None` bei IOF-XML) und `placement_from_offset` und `offset_from_placement`, die einen Nummernversatz in eine
  Nummernlage umrechnen und zurück. Neu öffentlich sind die Teile von `xml`, die der Leser der
  Beschreibungssymbole in freemapper-print braucht. Wer `Control` oder `Course` selbst baut, ergänzt `id: None`.
  Die Einpassung hängt am Feature `fit` (standardmäßig an); ohne es baut die Bibliothek ohne `freemapper-omap`.
  Entscheidung 0013.

## [0.2.0] - 2026-11-09

### Hinzugefügt

- freemapper-rules: Regelprofile für Prüfungen als TOML-Dateien, gelesen und zu einem Regelsatz zusammengeführt.
  Die Anwendung beschreibt in einem `Schema`, welche Prüfregel-Schlüssel, Wertnamen, Einheiten, Tabellen und
  Filter es gibt. Übernommen aus freemapper-courseplan 0.4.0 mit gleichem Dateiformat, gleichem Zusammenführen
  und gleichen `RulesError`-Texten. Aus freemapper-print kommen dazu: Wertnamen je Schlüssel, Bereichsprüfung der Zahlen
  nach Einheit, Schlüssel ohne Filter, eigene Prüfungen der Anwendung für Tabellen und Werte, und
  `RuleSet::pick`, das bei mehr als einer passenden Regel mit dem neuen Fehler `Ambiguous` abbricht. Filter heißen jetzt
  nach ihrem Feld (`map_kinds`, `disciplines`, `print_scales`) statt fester Felder der Regel. Eine Regel, die
  die eigenen Vorschläge des Programms zitiert, braucht eine Notiz. Entscheidung 0011.

### Geändert

- freemapper-text 0.2.0 hat den Trait `Localize` nicht mehr. Für Nutzer von 0.1.0 ist das eine inkompatible
  Änderung: Eine Anwendung, die ihn importiert, definiert ihn selbst, wie es freemapper-courseplan und
  freemapper-print schon tun.

### Entfernt

- freemapper-text: der Trait `Localize`. Keine Anwendung konnte ihn nutzen, weil die Orphan-Regel verbietet,
  ihn für Fehlertypen aus einer dritten Bibliothek zu implementieren. Anwendungen behalten ihren eigenen Trait;
  wer `freemapper_text::Localize` importiert, definiert ihn selbst (Nachtrag zu Entscheidung 0010).

## [0.1.0] - 2026-11-09

### Hinzugefügt

- Grundgerüst: Arbeitsbereich, CI auf Linux, macOS und Windows, Entscheidungen 0001 bis 0007.
- freemapper-text: Programmtexte aus Fluent-Katalogen. Die Anwendung bringt ihre `.ftl`-Dateien mit, die
  Bibliothek erkennt die Sprache (`--lang`, `FREEMAPPER_LANG`, `LC_ALL`, `LC_MESSAGES`, `LANG`), nimmt Englisch,
  wenn ein Text fehlt, und prüft Kataloge mit `Catalog::problems`. Übernommen aus freemapper-courseplan 0.4.0
  mit gleichem Verhalten; Entscheidung 0010.
- freemapper-fs: Schreiben, Kopieren und Löschen im Projektordner, das keiner Verknüpfung folgt. Jede Datei
  entsteht als neue Teildatei und wird dann über das Ziel umbenannt; eine Verknüpfung am Ziel wird ersetzt, ihr
  Ziel bleibt unberührt. Ein Pfad, dessen Ordner über eine Verknüpfung aus dem Projektordner führt, wird
  abgelehnt. Kopien lesen nur Dateien des Projekts selbst. Übernommen aus freemapper 0.6.2 mit gleichem
  Verhalten, nur nennen die Fehlertexte keine Anwendung mehr, und `remove_stale_parts_inside` gibt einen
  abgelehnten Ordner als Fehler zurück, statt selbst eine Warnung auszugeben. Dazu kommen die Entscheidungen
  0008 und 0009 (vorher freemapper 0059 und 0060).
