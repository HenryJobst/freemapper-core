# 0055. The signage look as an opt-in layer of the suite frame

Date: 2026-12-14
Status: Accepted, supplements [0030](0030-one-look-for-the-suite-pages.md)

## Context
freemapper-print gave its editor a new look (print ADR 0090): flat colour, the orange of the control flag as the
accent with ink text on it, a pictogram before tree rows and notices, a dark title bar, restyled controls and
dialogs, light and dark. It lives in print's `app.css`, which overrides the token values of 0030. The user wants
the same look available to the other suite pages, but freemapper and freemapper-courseplan must not change until
the user decides for each of them *(user)*. ADR 0030 fixes the token names and says apps change values only
through new core tags; the suite accent is freemapper's blue.

## Decision
- `freemapper-web` gets a second stylesheet `suite/suite-signage.css` and the icons `suite/icons/*.svg`
  (warning, info, error, chevron, chevron-light), served below the token like the other suite files.
- Every rule is scoped to `body.frame.signage` (tokens) or `.signage ...` (elements). A page without the class
  is unchanged. `suite.css`, its token names and its values (the blue accent) stay as they are. A test
  checks that every selector in the file starts with the class.
- Setting the class takes the accent with it: `--accent`, `--on-accent`, `--sel` and `--bg` (and the other suite
  tokens) get the orange and silver values. An app that sets the class and wants another accent, freemapper with
  its blue for example, overrides those tokens in its own CSS, which loads after this file.
- With the class, the file gives new values for the suite's tokens, adds the tokens `--surface --head --on-head
  --tile-warning --tile-info --tile-error --pick --field --radius` (only in this file), and styles the menu bar,
  status line, buttons, inputs, selects, toolbar, banner, tree and dialogs. `--app-name: "name"` puts the app's
  name in the title bar.
- The tree shows one pictogram tile per row. The app picks it by setting `--glyph: url(...)` and optionally
  `--tile` on a row; the file has no knowledge of any app's rows. `tree.js` is unchanged.
- App-specific parts (panes, the sheet, properties, which row gets which pictogram) stay in the app.
- The icons count toward the budget of every program, because `suite_assets()` hands them to the page-rules
  check. They add about 1 KiB; the file about 7 KiB.
- Whether an app sets the class is that app's and the user's decision. print sets it first. The accent question
  (blue or orange) stays open for freemapper, where orange and yellow are map colours.

## Consequences
- The suite has two looks until the apps decide. An app that never sets the class keeps the first one.
- A later look change is one new file instead of changing 0030's tokens for everyone.
- Cost if wrong: delete the file and the icons; no app but print uses them yet.

Source: print ADR 0090 and the session agreement with freemapper (2026-12-14).
