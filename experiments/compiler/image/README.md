# The data of a standalone program

A standalone program contains `image.bin` (`src/image.rs`): scopes, declarations, grammars, and
the constants of the compiled code. This experiment makes the image smaller and the start
faster. The behavior and the error messages stay the same.

## Method

A temporary change of `Writer` recorded the path of the record for each byte. The gzip number of
a part is the difference between the complete image and the image without this part. The parts
share repeated content, so the sum of these numbers is not the total. The start is the time of
the first `repl_evaluate`, without the compilation of the Wasm file. All builds use `-Os`.

## Where the bytes are

The checker, 83 modules, in bytes:

| Part | Before | gzip | After | gzip |
| --- | ---: | ---: | ---: | ---: |
| Alias tables | 1,606,274 | 707,980 | 16,037 | 2,912 |
| Module text | 800,157 | 297,094 | 799,995 | 220,005 |
| Bindings, functions, constructors | 530,532 | 354,692 | 219,636 | 79,035 |
| Names and other texts | 364,298 | 74,398 | 364,298 | 68,893 |
| Types | 281,044 | 179,953 | 85,201 | 27,085 |
| Positions | 236,663 | 185,241 | 79,593 | 41,961 |
| Datatype tables | 103,229 | 56,263 | 39,942 | 9,799 |
| Other tables of a scope | 89,632 | 65,587 | 75,386 | 21,467 |
| Hashes of the syntax of functions | 80,752 | 107,539 | in functions | |
| Grammars | 72,721 | 11,309 | 53,788 | 9,524 |
| Constants of compiled code | 48,655 | 27,604 | 49,313 | 24,143 |
| Total | 4,213,957 | 1,603,270 | 1,783,181 | 488,955 |

## Where the time was

Node.js needed 113 ms for the start of the checker with optimized Wasm code. 101 ms of it was the
image: 64 ms for the tables of the modules, 31 ms for the search in the table of names, and 10 ms
for the module texts. These parts overlap. The image now needs about 40 ms. A normal start takes
longer, because V8 first runs code without optimization.

In plain QL, the image needs only 2.4 ms with optimized code. The rest of the start is the
compilation in V8 and the computation of the expression. A smaller image thus gives almost no gain.

## Results

All sizes are the complete Wasm file in bytes, `gzip -9`. The start is in Node.js, the median of
11 processes, in milliseconds. The time in Node.js has two groups, so the minimum is not useful.

| Program | File before | gzip | File after | gzip | Start before | after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Checker | 15,398,143 | 4,546,039 | 12,975,821 | 3,410,036 | 331 | 188 |
| Plain QL | 3,521,508 | 1,184,064 | 3,508,620 | 1,176,295 | 58 | 59 |
| Counter | 3,372,993 | 1,148,996 | 3,371,177 | 1,145,441 | 39 | 39 |
| State studio | 3,930,591 | 1,290,991 | 3,912,151 | 1,277,267 | 47 | 45 |

In Chromium, the start of the checker decreases from 252 ms to 149 ms. Compilation, start, and
first check of `Rich` decrease from 1,364 ms to 1,262 ms (`browser.cjs`, five rounds). With the median
of 15 browsers, the second check of `Graph` increases from 621 ms to 681 ms, and the later checks
are equal. The cause is not known. The Wasm memory after the start decreases from 36.5 MB to
25.3 MB.

## Changes

1. Equal payloads occur once. Before, only one payload at one address occurred once.
2. The table of aliases or datatypes of a module contains only the differences from the most
   similar earlier table.
3. The reader finds each name once in the table of names.
4. A module that extends other modules has a flag for each inherited binding, and no copy.
5. A position is relative to the position before it.
6. A number replaces the MD5 hash of the syntax of a declared function.
7. Each module text is read once, not two times.

## Rejected

- **References relative to the last payload.** The image became 13 % larger after gzip.
- **A qualified name as two texts.** The file of the checker became 1.8 % smaller, but only 0.3 %
  after gzip. The start was not faster.
- **Module text without its words.** The program needs the line breaks and the white space for
  positions. With only these, the text needs 77 KB after gzip in place of 189 KB. But the error
  `UndeclaredType` searches the name of the type in the text, and a type can come from a value at
  run time. The position of this error could change. If the text keeps the names of all types, the
  estimated gain is 1.5 % of the file after gzip.

## Rules for changes

- `scopes_are_equal_after_a_read` writes, reads, and writes an image. Extend its modules for a new
  record.
- A record must write a position before the records in it. The distances are then small.
- `Writer::key` must get the same content as `Writer::data`, but with absolute numbers. Two
  payloads with equal keys become one payload.
