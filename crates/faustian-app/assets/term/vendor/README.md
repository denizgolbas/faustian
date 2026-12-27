# xterm.js, as published

The terminal island (`src/term.rs`) draws with these files. They are the npm packages' files,
unchanged: no patch, no build step. A test (`term::tests::the_vendored_files_are_the_published_ones`)
checks their sha256 against this table.

| File | Package | Version | Licence | From the package |
| --- | --- | --- | --- | --- |
| `xterm.js` | `@xterm/xterm` | 6.0.0 | MIT (`LICENSE.xterm`) | `lib/xterm.js` |
| `xterm.css` | `@xterm/xterm` | 6.0.0 | MIT (`LICENSE.xterm`) | `css/xterm.css` |
| `addon-fit.js` | `@xterm/addon-fit` | 0.11.0 | MIT (`LICENSE.addon-fit`) | `lib/addon-fit.js` |

npm integrity of the packages (checked against the downloaded tarballs):

- `@xterm/xterm@6.0.0`: `sha512-TQwDdQGtwwDt+2cgKDLn0IRaSxYu1tSUjgKarSDkUM0ZNiSRXFpjxEsvc/Zgc5kq5omJ+V0a8/kIM2WD3sMOYg==`
- `@xterm/addon-fit@0.11.0`: `sha512-jYcgT6xtVYhnhgxh3QgYDnnNMYTcf8ElbxxFzX0IZo+vabQqSPAjC3c1wJrKB5E19VwQei89QCiZZP86DCPF7g==`

sha256 of the files here:

- `xterm.js`: `14903579ff54664cd72f8e8699e6961a6272c21863ec1c3b118cdc8af5d4a972`
- `xterm.css`: `854a7c0fb70e8b1a083c16797ab827299fb18744f5ad34f227b48337e33293c6`
- `addon-fit.js`: `ba3ea256ce0620a0992a197d6c9baea64823fc93d8da07a9e366ca9943c18527`

Only these two packages are loaded. No link add-on, and no add-on that makes requests. The
island's CSP also blocks every connection (`connect-src 'none'`).
