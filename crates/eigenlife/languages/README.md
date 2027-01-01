# Languages

Each file here is a language of the BFF family. To make your own, copy one, change it
and run `eigenlife run --lang my-language.txt`.

A line is a word followed by its values:

| Word | Meaning |
|---|---|
| `title`, `about` | what people see |
| `<` `>` | move the first head back or forward |
| `{` `}` | move the second head back or forward |
| `.` | copy the byte under the first head to the second |
| `,` | copy the byte under the second head to the first |
| `;` | like `,`, then move the second head forward |
| `+` `-` | add or subtract one under the first head |
| `[` `]` | repeat until the first head is on a zero |
| `(` `)` | the same, but jump a fixed 8 bytes and don't look for a match |
| `zero` | the bytes that count as zero (only 0, unless you say otherwise) |
| `heads tape` | the first two bytes of a pair say where its heads start |
| `replicator` | a program that copies itself, to plant in a soup |
| `mirrored` | the same, if copies come out backwards: its end mirrors its start |

After an instruction come the bytes that stand for it, in any mix of numbers (`91`),
characters (`[`), ranges (`16-23`) and steps (`6/16` is every 16th byte from 6). Bytes
you don't mention do nothing, and a line starting with `#` is a comment.

Write a replicator in the instructions above, such as `[{.>]`, and in numbers. `_` is a
byte that does nothing, and the rest of the program is filled with those.
