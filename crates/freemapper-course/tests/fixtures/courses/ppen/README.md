# Purple Pen fixtures

Three test events from Purple Pen's repository, copied unchanged on 2026-11-09 (freemapper-print M3 Task 4).
They and this README came over from freemapper-print, commit `918cec2`, with the course reader.

Source: https://github.com/petergolde/PurplePen, commit `201417f97bb69302e3e0db123f428870e0914515`
(2026-11-07).

| File here | Path in the Purple Pen repository | SHA-256 | What it covers |
|---|---|---|---|
| `lincoln-park.ppen` | `src/TestFiles/controller/Lincoln Park.ppen` | `686e07e7…c324e8` | One course; a leg with a bend and a gap; circle gaps in the old (bit string) and the new (angle) form; descriptions; no `<standards>` element, so the description standard is the default 2004. |
| `overlapper.ppen` | `src/TestFiles/courserenderer/Overlapper.ppen` | `9f8cd545…4c2f78` | Two normal courses at print scales 7500 and 10000, a score course, a crossing point, a `number-location`, circle gaps in the old form only, water and forbidden-route specials. |
| `sampleevent8.ppen` | `src/TestFiles/descriptions/sampleevent8.ppen` | `d8d4872f…f1fb` | Description standard 2018, full description rows including column F text (`5x5\|3`), a map-exchange control, map exchanges at normal controls (`map-exchange="true"`), a water special and a descriptions special. |

Full hashes: `686e07e774a94a650d5169a268661201ec3dff3186d1dc2c79c2247743c324e8`,
`9f8cd5455c3957f492e2169eef5085933e00bb2de60ff1c9cff77740c4162f78`,
`d8d4872f040f56dc9ec2c8728e70e530d63331ee5cb19cb399e2abbec288f1fb`.

## Course variations (2026-12-05)

Three more events, the relay baselines that belong to them, copied unchanged on 2026-12-05 for the course
variations (forks and loops). They are the oracle for the letters and codes of `freemapper-course`'s
`variation` module (`tests/variations.rs`).

Source: https://github.com/petergolde/PurplePen, commit `bcd20c43c15a1f7746c68fa1ea9c881228ea5aee`.

| File here | Path in the Purple Pen repository | SHA-256 | What it covers |
|---|---|---|---|
| `variations.ppen` | `src/TestFiles/queryevent/variations.ppen` | `89bf7181…f73b10` | `Course 1`: a fork whose branch A holds a loop of three (one body with a fork) and then a fork of three; `SimpleForks`: two forks in sequence. `QueryEventTests.cs` (lines 2045-2111) gives the path ↔ code pair `AEFDCI` and the list of all 37 codes. |
| `relay.ppen` | `src/TestFiles/relay/relay.ppen` | `3183a2b6…174835` | `Course 1` as above; `TwoWayBranch`, `ThreeWayBranch`, `FiveWay` (a fork at the start); `DoubleBranch` (two forks in sequence); `ThreeLoop`; `LoopWithBranches` (forks in two bodies of one loop, one joining at the loop's exit); `NestedBranch` (a fork in each branch of a fork). |
| `gaffle.ppen` | `src/TestFiles/relay/gaffle.ppen` | `a5336e9a…802189` | `Nested Fixed`: a fork of three, then a fork whose second branch holds two forks in sequence. |
| `relay/twowayfork.txt` | `src/TestFiles/relay/twowayfork.txt` | `0beef6b2…a8be58` | Codes Purple Pen assigned to relay teams on `TwoWayBranch` (`RelayVariationsTests.GenerateAssignment1`). |
| `relay/threeloop.txt` | `src/TestFiles/relay/threeloop.txt` | `ac3255ed…392538` | The same for `ThreeLoop` (`GenerateAssignment2`). |
| `relay/doublebranch.txt` | `src/TestFiles/relay/doublebranch.txt` | `6025e897…96bb7c` | `DoubleBranch` (`GenerateAssignment3`). |
| `relay/loopwithbranches.txt` | `src/TestFiles/relay/loopwithbranches.txt` | `e9a7c333…260d06` | `LoopWithBranches` (`GenerateAssignment4`). |
| `relay/nestedbranches.txt` | `src/TestFiles/relay/nestedbranches.txt` | `fe1527f9…25d5a7` | `NestedBranch` (`GenerateAssignment5`). |
| `relay/complexuneven.txt` | `src/TestFiles/relay/complexuneven.txt` | `7dc9a7fa…8781f8` | `Course 1` of `relay.ppen` (`GenerateAssignment6`). |
| `relay/twowayfixed.txt` | `src/TestFiles/relay/twowayfixed.txt` | `d90e4abb…ef2ed1` | `ThreeWayBranch` (`FixedBranches1`). |
| `relay/fivewayfixed.txt` | `src/TestFiles/relay/fivewayfixed.txt` | `cb4a7412…859e36` | `FiveWay` (`FixedBranches6`). |
| `relay/fixedinnnerbranch.txt` | `src/TestFiles/relay/fixedinnnerbranch.txt` | `6b5ee85c…1f66cd` | `Nested Fixed` of `gaffle.ppen` (`FixedBranches9`; the file name is Purple Pen's). |
| `relay/doublebranch_baseline.xml` | `src/TestFiles/relay/doublebranch_baseline.xml` | `34facb86…02d3d7` | The team table Purple Pen's IOF XML 3.0 export wrote for `DoubleBranch` (`TeamCourseAssignment`, 143 teams of 6 legs, `CourseName` `DoubleBranch <code>`, `CourseFamily` `DoubleBranch`); the oracle of `tests/teams.rs`. The name is lower case in the repository. |
| `relay/small-teams.xml` | made by hand, not from Purple Pen | n/a | Two teams, a family whose name has a space and a digit (`Wald 1`), a team with `TeamName` only, and an unknown element. Licence: AGPL-3.0-or-later, as the repository. |

Each baseline uses every variation of its course at least once, so its distinct codes are all the codes of
that course. The test of each file is named in `RelayVariationsTests.cs` at the same commit. The baselines
keep their CRLF line ends (`.gitattributes`).

The team table has no licence header (it is generated XML, with no comment); the licence below is Purple Pen's as a
whole, as for the other files. Its SHA-256 in full is
`34facb862c47d40520656634fa9158af5dc9b980e1fa1f1d25d34a602eb263d7`; it keeps its CRLF line ends. Its legs are the
same six codes of `DoubleBranch` as `relay/doublebranch.txt`.

Full hashes of the table's other files, in order:
`89bf718128fae44d7649502f424eddc0d9973c706409d8e9873627afe3f73b10`,
`3183a2b648e6a6c38d2323a5f672dc3ed406e5395bfdf0a2a5f33440c8174835`,
`a5336e9a10e55f006aa29625d71d5251aebc833641ddc2ec8ad1b89bc6802189`,
`0beef6b2ff4cfff6168c3bd25f8217c992dcc1dd08121d53742b273f6fa8be58`,
`ac3255ed4292cf08a0f1a367c0678497a2a38eb02aaad454374bcc9a21392538`,
`6025e897e56538007e84fb10d1760e4461ccab7e2896e096fd65aa58a296bb7c`,
`e9a7c333396c005396968dc230a6d64fd1fa20226a1994834490162fb6260d06`,
`fe1527f915eb0bba38a1ac87848f36819d0e6400ae65ca21d826e66ab725d5a7`,
`7dc9a7fa41e8e8ec028dece181cea7ae65ef747f4d19aed342fe4697418781f8`,
`d90e4abb981813574191bdf59d44b465bb3bb0508d30a58e0381e5b683ef2ed1`,
`cb4a7412a50c9537e31f74531d09e33d6b2d88e6bf228dbfeb9852631f859e36`,
`6b5ee85c226e14c9f33bb8d8e045d715283f405b40a73f632c7ad99a211f66cd`.

The licence is the BSD 3-clause text below, Purple Pen's as a whole. At this commit the headers of
`src/PurplePenCore/EventDB.cs` ("Copyright (c) 2006-2008, Peter Golde"), `src/PurplePenCore/QueryEvent.cs` and
`src/PurplePen_Tests/PurplePen/QueryEventTests.cs` carry it word for word; `src/PurplePenCore/RelayVariations.cs` and
`RelayVariationsTests.cs` carry no header, and the user documentation states it as the Purple Pen licence
(`doc/userdocs/WebSite/license.htm`, "Copyright © 2006-2007, Peter Golde"). The repository has no top-level
licence file, and the fixture files carry no header of their own. No Microsoft Public License text was found in
any of these files. The tests change the fixtures only in memory (for example to add unknown elements).

## Course data and flag parts (2026-12-05)

| File here | Source | What it covers |
|---|---|---|
| `course-data.ppen` | made by hand in Purple Pen's file format (shaped after `lincoln-park.ppen`, attribute names and values from `EventDB.cs` at commit `201417f97bb69302e3e0db123f428870e0914515`: `Course.ReadAttributesAndContent`, `Leg.ReadAttributesAndContent`), not saved by Purple Pen. Licence: AGPL-3.0-or-later, as the repository. | Course `Long` with `first/@control-number`, `options/@load`, `@hide-from-reports`, `@course-length` and a secondary title; course `Short` with none of them; four legs with `flagging` of the kinds `beginning-part`, `end-part`, `all` and `map-issue-middle` (each partial kind with its point, which is a bend). Nobody has opened it in Purple Pen; the strict check in `purple_pen_strict.rs` holds it to the attributes the reader of that commit knows. |
| `score-points.ppen` | made by hand in Purple Pen's file format (shaped after `course-data.ppen`, 2026-12-15, attribute names from `EventDB.cs` at commit `201417f97bb69302e3e0db123f428870e0914515`: `CourseControl.ReadAttributesAndContent`), not saved by Purple Pen. Licence: AGPL-3.0-or-later, as the repository. | A score course `Score` with `course-control/@points` of 10, 20 and 30 on three controls and none on the rest. Nobody has opened it in Purple Pen; the strict check in `purple_pen_strict.rs` holds it to the attributes the reader of that commit knows. |

## Extras (2026-12-18)

| File here | Source | What it covers |
|---|---|---|
| `extras.ppen` | made by hand in Purple Pen's file format on 2026-12-18 (shaped after `lincoln-park.ppen` and `sampleevent8.ppen`; attribute names and the order of the elements from `EventDB.cs` at commit `201417f97bb69302e3e0db123f428870e0914515` and the attribute audit `RULES` in `purple_pen_strict.rs`), not saved by Purple Pen. Licence: AGPL-3.0-or-later, as the repository. **Not opened in Purple Pen**: the author has no Purple Pen file with these elements, so the strict check is the only test that it loads. | One course `Mixed` with a map issue point before the start (`control kind="map-issue"`), a start with text lines before and after, a control with a 5 by 5 punch pattern, its own text and a text line, a finish with a text line, and a visit with text lines before and after; a rectangle (dashed, CMYK colour, corner radius) and an ellipse (double line); the punch card, the full `course-appearance` (every attribute), `descriptions` in German and purple, `ocad`, and two `custom-symbol-text` elements (one with a plural, a gender and cases, one with markup characters). |

## Licence

```
Copyright (c) 2006-2008, Peter Golde
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

1. Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

3. Neither the name of Peter Golde, nor "Purple Pen", nor the names
of its contributors may be used to endorse or promote products
derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY
OF SUCH DAMAGE.
```
