# Your own widgets

Put a `.json` file in `%APPDATA%\Gumdrop\widgets` and open the board. Up to six are shown.

| Name | Meaning |
| --- | --- |
| `title` | The small text at the top |
| `url` | A web address that answers with JSON. It must start with `https://` |
| `file` | Or a JSON file on this PC, for example one that a script of yours writes |
| `every` | Minutes between updates while the board is open. A website is asked at most once a minute |
| `show` | The big text. `{a.b.0}` is replaced by that value from the answer |
| `note` | The small text at the bottom |

A widget cannot run code. Do not put passwords or keys in the address, because the file is plain text.
