# 0065. Texts of the control description

Date: 2026-12-24
Status: Accepted, extends ADR 0017, 0048 and 0060

## Context
freemapper-print draws the control description and should print what Purple Pen prints there: text lines, a key of own
symbol texts and a sentence per control (print issue #33). `PpenExtras` has most of the texts, but its keys are
positions in the event, and a printed variation is no course of that event. `read_ppen_full` also refuses a file for a
broken punch pattern. The sentence needs plural, gender and case, which the symbol table dropped.

## Decision
- `read_ppen_descriptions` returns `DescriptionTexts`. It is keyed by what a variation keeps: the course id, the control
  code and the id of the course-control. `VariationCourse::visits` gives the course-control of each stop of a
  variation. It looks at no punch pattern and no appearance setting. A text over the limit or an unusable attribute of a symbol text is an error, and the caller
  prints the courses without their texts.
- `description_symbols` builds the sentences: `control_text`, `directive_text` and `custom_symbol_text`. The rules are
  those of Purple Pen's `Textifier.cs` and `SymbolDB.FindBestText` at 201417f, and its English test cases are ours.
- The sentences differ from Purple Pen in these places. The decimal separator follows the language of the text. An unknown
  symbol adds nothing. A placeholder a pattern may not have stays as written, and so does a doubled brace. "Between" in its form for two like features
  works in column G. The map flip (15.6) reads "Karte wenden" in German, because the embedded file has only English.
  Railroad tracks (5.26) lack a German text too and stay English, as in Purple Pen.
- Limits: eight sizes in column F, twelve characters per number, 40,000 bytes per sentence. Own symbol texts may repeat
  `{0}` and nest, so a file of a few kilobytes could otherwise ask for terabytes.
- An own text in the old form (right inside `custom-symbol-text`) of a look (8.x) gets the ` {0}` it lacks, as in
  Purple Pen. This changes what `read_ppen_full` returns for such a file, too.
- Only German and English are built in, as before (ADR 0017).
- Present functions and structs stay as they are.

## Consequences
- The German sentences are as good as Purple Pen's texts: "Stein, 1,5m Höhe", "Zwischen den Steinen".
- A Purple Pen update of the texts reaches the sentences through the embedded file.

Source: freemapper-print issue #33; design approved by the user on 2026-12-24.
