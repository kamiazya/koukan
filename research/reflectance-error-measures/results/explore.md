## Exploration after the registration: C and E, every binary32 q in [0, 2^17]

### Errors

| range | form | inputs | max ULP | max relative | max absolute | max sRGB value | max PQ value | max CIEDE2000 (grey) | negative | zero | NaN/inf | undecided ULP |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| [0, 2^17] | C | 1207959553 | 3.000e0 at 1.2361532 | 1.766e-7 at 31.153105 | 1.341e-7 at 4.4747065e-8 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 1230 |
| [0, 2^17] | E | 1207959553 | 2.000e0 at 0.25006503 | 1.331e-7 at 127.12889 | 8.938e-8 at 1.4885122e-8 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 1230 |

### Codes: inputs whose code differs from that of the real value (largest difference)

| range | form | srgb8 x1 | srgb8 x4 | srgb8 x16 | srgb8 x256 | pq10 x1 | pq10 x4 | pq10 x16 | pq10 x256 |
|---|---|---|---|---|---|---|---|---|---|
| [0, 2^17] | C | 750 (1) | 127 (1) | 120 (1) | 88 (1) | 701 (1) | 1799 (1) | 981 (1) | 395 (1) |
| [0, 2^17] | E | 515 (1) | 118 (1) | 118 (1) | 88 (1) | 639 (1) | 1322 (1) | 844 (1) | 383 (1) |

### Criteria: ok, or the number of violations and the first q

| range | form | U | Rel | Abs | AbsD | S1 | Shalf | P1 | Phalf | E1 | Pos | NonNeg | Mono |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| [0, 2^17] | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| [0, 2^17] | E | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |

| form | max fractional ULP | ULP distance 0 / 1 / 2 / 3 / 4+ | increases between neighbours |
|---|---|---|---|
| C | 2.9497 at 31.153105 | 943081761 / 250290186 / 14579517 / 8089 / 0 | 0 |
| E | 2.2305 at 127.12889 | 963464409 / 243979471 / 515673 / 0 / 0 | 0 |
