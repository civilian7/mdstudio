# License templates

Standard license texts used by `tools/licenses/crate-list.py` only for crates whose package ships no
license file (see `docs/48-license-gaps.md`). They are never fetched from the network.

| File | Source (local copy) | Placeholder |
|---|---|---|
| `MIT.txt` | SPDX `MIT` standard text | `{copyright}` |
| `Apache-2.0.txt` | `serde-1.0.210/LICENSE-APACHE` (crates.io package, full Apache-2.0 text) | none |
| `Zlib.txt` | SPDX `Zlib` standard text | `{copyright}` |
| `BSD-2-Clause.txt`, `BSD-3-Clause.txt` | SPDX standard texts | `{copyright}` |
| `ISC.txt` | SPDX `ISC` standard text | `{copyright}` |
| `CC0-1.0.txt` | `constant_time_eq-0.4.2/LICENSE-CC0` (full legal code) | none |
| `MPL-2.0.txt` | `cssparser-0.37.0/LICENSE` (full MPL-2.0 text) | none |
| `BSL-1.0.txt` | `ryu-1.0.23/LICENSE-BOOST` | none |
| `Unlicense.txt` | `aho-corasick-1.1.4/UNLICENSE` | none |

`{copyright}` is filled with `Copyright (c) <Cargo.toml authors>` (or `Copyright (c) the <crate> authors`
when `authors` is empty). The app shows these as "standard text" so they are not mistaken for a file the
crate ships.
