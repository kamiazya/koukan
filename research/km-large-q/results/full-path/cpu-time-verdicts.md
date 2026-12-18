| file | rep | set | comparison | difference of medians (ns) | larger spread (ns) | verdict |
|---|---|---|---|---|---|---|
| 1 | 0 | R1 | C vs A (pg_body) | -0.004 | 2.452 | not distinguished |
| 1 | 0 | R1 | CF if vs C | +0.420 | 0.443 | not distinguished |
| 1 | 0 | R1 | CF select vs CF if | +0.232 | 0.345 | not distinguished |
| 1 | 0 | R1 | CF if vs A (pg_body) | +0.416 | 2.452 | not distinguished |
| 1 | 0 | R2 | C vs A (pg_body) | -1.773 | 1.394 | faster |
| 1 | 0 | R2 | CF if vs C | +3.531 | 1.243 | slower |
| 1 | 0 | R2 | CF select vs CF if | +0.512 | 1.243 | not distinguished |
| 1 | 0 | R2 | CF if vs A (pg_body) | +1.758 | 1.394 | slower |
| 1 | 0 | q>=2^24 | C vs A (pg_body) | +0.053 | 0.930 | not distinguished |
| 1 | 0 | q>=2^24 | CF if vs C | +0.403 | 0.930 | not distinguished |
| 1 | 0 | q>=2^24 | CF select vs CF if | +0.265 | 0.405 | not distinguished |
| 1 | 0 | q>=2^24 | CF if vs A (pg_body) | +0.456 | 0.405 | slower |
| 1 | 0 | R1 sorted by q | C vs A (pg_body) | -0.026 | 0.394 | not distinguished |
| 1 | 0 | R1 sorted by q | CF if vs C | +0.455 | 0.394 | slower |
| 1 | 0 | R1 sorted by q | CF select vs CF if | +0.240 | 0.305 | not distinguished |
| 1 | 0 | R1 sorted by q | CF if vs A (pg_body) | +0.429 | 0.316 | slower |
| 1 | 1 | R1 | C vs A (pg_body) | +0.028 | 0.347 | not distinguished |
| 1 | 1 | R1 | CF if vs C | +0.434 | 0.326 | slower |
| 1 | 1 | R1 | CF select vs CF if | +0.260 | 0.307 | not distinguished |
| 1 | 1 | R1 | CF if vs A (pg_body) | +0.462 | 0.347 | slower |
| 1 | 1 | R2 | C vs A (pg_body) | -1.752 | 0.674 | faster |
| 1 | 1 | R2 | CF if vs C | +3.574 | 0.850 | slower |
| 1 | 1 | R2 | CF select vs CF if | +0.465 | 2.069 | not distinguished |
| 1 | 1 | R2 | CF if vs A (pg_body) | +1.822 | 0.850 | slower |
| 1 | 1 | q>=2^24 | C vs A (pg_body) | +0.051 | 0.366 | not distinguished |
| 1 | 1 | q>=2^24 | CF if vs C | +0.409 | 0.300 | slower |
| 1 | 1 | q>=2^24 | CF select vs CF if | +0.254 | 0.257 | not distinguished |
| 1 | 1 | q>=2^24 | CF if vs A (pg_body) | +0.460 | 0.366 | slower |
| 1 | 1 | R1 sorted by q | C vs A (pg_body) | +0.081 | 0.361 | not distinguished |
| 1 | 1 | R1 sorted by q | CF if vs C | +0.374 | 0.361 | slower |
| 1 | 1 | R1 sorted by q | CF select vs CF if | +0.261 | 0.241 | slower |
| 1 | 1 | R1 sorted by q | CF if vs A (pg_body) | +0.455 | 0.280 | slower |
| 2 | 0 | R1 | C vs A (pg_body) | +0.002 | 1.512 | not distinguished |
| 2 | 0 | R1 | CF if vs C | +0.424 | 0.226 | slower |
| 2 | 0 | R1 | CF select vs CF if | +0.284 | 0.226 | slower |
| 2 | 0 | R1 | CF if vs A (pg_body) | +0.426 | 1.512 | not distinguished |
| 2 | 0 | R2 | C vs A (pg_body) | -1.669 | 1.885 | not distinguished |
| 2 | 0 | R2 | CF if vs C | +3.506 | 0.684 | slower |
| 2 | 0 | R2 | CF select vs CF if | +0.432 | 0.115 | slower |
| 2 | 0 | R2 | CF if vs A (pg_body) | +1.837 | 1.885 | not distinguished |
| 2 | 0 | q>=2^24 | C vs A (pg_body) | +0.005 | 0.593 | not distinguished |
| 2 | 0 | q>=2^24 | CF if vs C | +0.406 | 0.214 | slower |
| 2 | 0 | q>=2^24 | CF select vs CF if | +0.279 | 0.214 | slower |
| 2 | 0 | q>=2^24 | CF if vs A (pg_body) | +0.411 | 0.593 | not distinguished |
| 2 | 0 | R1 sorted by q | C vs A (pg_body) | -0.004 | 0.726 | not distinguished |
| 2 | 0 | R1 sorted by q | CF if vs C | +0.411 | 0.242 | slower |
| 2 | 0 | R1 sorted by q | CF select vs CF if | +0.290 | 0.242 | slower |
| 2 | 0 | R1 sorted by q | CF if vs A (pg_body) | +0.407 | 0.726 | not distinguished |
| 2 | 1 | R1 | C vs A (pg_body) | +0.021 | 0.744 | not distinguished |
| 2 | 1 | R1 | CF if vs C | +0.403 | 1.361 | not distinguished |
| 2 | 1 | R1 | CF select vs CF if | +0.300 | 1.361 | not distinguished |
| 2 | 1 | R1 | CF if vs A (pg_body) | +0.424 | 1.361 | not distinguished |
| 2 | 1 | R2 | C vs A (pg_body) | -1.678 | 3.980 | not distinguished |
| 2 | 1 | R2 | CF if vs C | +3.503 | 0.371 | slower |
| 2 | 1 | R2 | CF select vs CF if | +0.448 | 2.117 | not distinguished |
| 2 | 1 | R2 | CF if vs A (pg_body) | +1.825 | 3.980 | not distinguished |
| 2 | 1 | q>=2^24 | C vs A (pg_body) | +0.000 | 1.040 | not distinguished |
| 2 | 1 | q>=2^24 | CF if vs C | +0.407 | 0.879 | not distinguished |
| 2 | 1 | q>=2^24 | CF select vs CF if | +0.288 | 0.253 | slower |
| 2 | 1 | q>=2^24 | CF if vs A (pg_body) | +0.407 | 1.040 | not distinguished |
| 2 | 1 | R1 sorted by q | C vs A (pg_body) | +0.019 | 0.495 | not distinguished |
| 2 | 1 | R1 sorted by q | CF if vs C | +0.372 | 0.212 | slower |
| 2 | 1 | R1 sorted by q | CF select vs CF if | +0.317 | 0.243 | slower |
| 2 | 1 | R1 sorted by q | CF if vs A (pg_body) | +0.391 | 0.495 | not distinguished |
