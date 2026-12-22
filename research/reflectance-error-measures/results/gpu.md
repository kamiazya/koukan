## Lavapipe, every 512th binary32 q

### Errors

| range | form | inputs | max ULP | max relative | max absolute | max sRGB value | max PQ value | max CIEDE2000 (grey) | negative | zero | NaN/inf | undecided ULP |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 2188033 | 1.356e4 at 90.68359 | 1.211e-3 at 97.43359 | 6.313e-6 at 90.68359 | 1.503e-2 at 97.43359 | 6.363e-2 at 97.43359 | 3.409e-3 at 90.68359 | 0 | 0 | 0 | 10 |
| Rkm | C | 2188033 | 2.000e0 at 1.4926627e-8 | 1.340e-7 at 5.59818e-5 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 10 |
| Rkm | CF | 2188033 | 2.000e0 at 1.4926627e-8 | 1.340e-7 at 5.59818e-5 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 10 |
| Rkm | D | 2188033 | 2.000e0 at 1.4926627e-8 | 1.549e-7 at 70.36328 | 1.338e-7 at 4.6943314e-6 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 10 |
| Rbody | A | 2351529 | 9.598e8 at 2895.75 | 1.000e0 at 2895.75 | 1.726e-4 at 2895.75 | 5.687e-1 at 2895.75 | 4.015e1 at 2895.75 | 8.931e-2 at 2895.75 | 0 | 77264 | 0 | 11 |
| Rbody | C | 2351529 | 2.000e0 at 1.4926627e-8 | 1.340e-7 at 5.59818e-5 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 11 |
| Rbody | CF | 2351529 | 2.000e0 at 1.4926627e-8 | 1.340e-7 at 5.59818e-5 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 11 |
| Rbody | D | 2351529 | 2.000e0 at 1.4926627e-8 | 1.549e-7 at 70.36328 | 1.338e-7 at 4.6943314e-6 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 11 |
| Rtype | A | 4177920 | 2.659e9 at 1.8446744e19 | inf at 1.8446744e19 | inf at 1.8446744e19 | 5.687e-1 at 2895.75 | 4.015e1 at 2895.75 | 8.931e-2 at 2895.75 | 1056254 | 847401 | 1048576 | 14 |
| Rtype | C | 4177920 | 5.201e8 at 1.8446744e19 | 1.000e0 at 1.8446744e19 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 1048576 | 0 | 14 |
| Rtype | CF | 4177920 | 8.388e6 at 4.253789e37 | 1.000e0 at 4.253789e37 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 49151 | 0 | 14 |
| Rtype | D | 4177920 | 8.388e6 at 4.253789e37 | 1.000e0 at 4.253789e37 | 1.338e-7 at 4.6943314e-6 | <1e-3 | <1e-3 | <1e-3 | 0 | 49151 | 0 | 14 |

### Codes: inputs whose code differs from that of the real value (largest difference)

| range | form | srgb8 x1 | srgb8 x4 | srgb8 x16 | srgb8 x256 | pq10 x1 | pq10 x4 | pq10 x16 | pq10 x256 |
|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 90 (1) | 136 (1) | 263 (1) | 0 (0) | 330 (1) | 392 (1) | 532 (1) | 661 (1) |
| Rkm | C | 2 (1) | 0 (0) | 0 (0) | 0 (0) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rkm | CF | 2 (1) | 0 (0) | 0 (0) | 0 (0) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rkm | D | 2 (1) | 0 (0) | 0 (0) | 0 (0) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rbody | A | 7403 (1) | 51256 (2) | 97009 (9) | 128174 (59) | 121159 (40) | 125222 (73) | 129027 (125) | 133777 (298) |
| Rbody | C | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rbody | CF | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rbody | D | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rtype | A | 7403 (1) | 51256 (2) | 97009 (9) | 178682 (59) | 226478 (40) | 263309 (73) | 299882 (125) | 370168 (298) |
| Rtype | C | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rtype | CF | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rtype | D | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |

### Criteria: ok, or the number of violations and the first q

| range | form | U | Rel | Abs | AbsD | S1 | Shalf | P1 | Phalf | E1 | Pos | NonNeg | Mono |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 87935 from 1.1256104 | 83944 from 1.236206 | 47978 from 3.123413 | ok | ok | ok | ok | ok | ok | ok | ok | 1470 from 5.960828e-8 |
| Rkm | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rkm | CF | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rkm | D | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | A | 251421 from 1.1256104 | 247430 from 1.236206 | 210032 from 3.123413 | ok | ok | 877 from 2895.75 | 101731 from 519.78125 | 115917 from 293.14063 | ok | 77264 from 2895.75 | ok | 10071 from 5.960828e-8 |
| Rbody | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | CF | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | D | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rtype | A | 2077812 from 1.1256104 | 2073821 from 1.236206 | 1339589 from 3.123413 | 1056254 from 16781312.0 | ok | 877 from 2895.75 | 161990 from 519.78125 | 221154 from 293.14063 | ok | 1903655 from 2895.75 | 1056254 from 16781312.0 | 14167 from 5.960828e-8 |
| Rtype | C | 1048576 from 1.8446744e19 | 1048576 from 1.8446744e19 | ok | ok | ok | ok | ok | ok | ok | 1048576 from 1.8446744e19 | ok | ok |
| Rtype | CF | 49151 from 4.253789e37 | 49151 from 4.253789e37 | ok | ok | ok | ok | ok | ok | ok | 49151 from 4.253789e37 | ok | ok |
| Rtype | D | 49151 from 4.253789e37 | 49151 from 4.253789e37 | ok | ok | ok | ok | ok | ok | ok | 49151 from 4.253789e37 | ok | ok |

## CPU, every 512th binary32 q

### Errors

| range | form | inputs | max ULP | max relative | max absolute | max sRGB value | max PQ value | max CIEDE2000 (grey) | negative | zero | NaN/inf | undecided ULP |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 2188033 | 1.553e4 at 90.28516 | 1.320e-3 at 90.28516 | 7.230e-6 at 90.28516 | 1.691e-2 at 90.28516 | 7.061e-2 at 90.28516 | 3.905e-3 at 90.28516 | 0 | 0 | 0 | 10 |
| Rkm | C | 2188033 | 2.000e0 at 1.4926627e-8 | 1.340e-7 at 5.59818e-5 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 10 |
| Rkm | CF | 2188033 | 2.000e0 at 1.4926627e-8 | 1.340e-7 at 5.59818e-5 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 10 |
| Rkm | D | 2188033 | 2.000e0 at 1.4926627e-8 | 1.549e-7 at 70.36328 | 1.338e-7 at 4.6943314e-6 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 10 |
| Rbody | A | 2351529 | 1.924e9 at 11589.0 | 1.558e3 at 99672.0 | 7.818e-3 at 92952.0 | 2.159e1 at 99564.0 | 1.722e2 at 99564.0 | 4.164e0 at 99564.0 | 615 | 75607 | 0 | 11 |
| Rbody | C | 2351529 | 2.000e0 at 1.4926627e-8 | 1.340e-7 at 5.59818e-5 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 11 |
| Rbody | CF | 2351529 | 2.000e0 at 1.4926627e-8 | 1.340e-7 at 5.59818e-5 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 11 |
| Rbody | D | 2351529 | 2.000e0 at 1.4926627e-8 | 1.549e-7 at 70.36328 | 1.338e-7 at 4.6943314e-6 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 11 |
| Rtype | A | 4177920 | 2.659e9 at 1.8446744e19 | inf at 1.8446744e19 | inf at 1.8446744e19 | 2.550e2 at 12580352.0 | 5.937e2 at 12580352.0 | 1.000e2 at 12580352.0 | 1060389 | 841863 | 1048576 | 14 |
| Rtype | C | 4177920 | 5.201e8 at 1.8446744e19 | 1.000e0 at 1.8446744e19 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 1048576 | 0 | 14 |
| Rtype | CF | 4177920 | 2.000e0 at 1.4926627e-8 | 7.118e-7 at 3.3973198e38 | 1.338e-7 at 4.3201726e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 14 |
| Rtype | D | 4177920 | 2.097e6 at 1.7014118e38 | 1.000e0 at 1.7014118e38 | 1.338e-7 at 4.6943314e-6 | <1e-3 | <1e-3 | <1e-3 | 0 | 16384 | 0 | 14 |

### Codes: inputs whose code differs from that of the real value (largest difference)

| range | form | srgb8 x1 | srgb8 x4 | srgb8 x16 | srgb8 x256 | pq10 x1 | pq10 x4 | pq10 x16 | pq10 x256 |
|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 90 (1) | 136 (1) | 264 (1) | 0 (0) | 333 (1) | 394 (1) | 533 (1) | 663 (1) |
| Rkm | C | 2 (1) | 0 (0) | 0 (0) | 0 (0) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rkm | CF | 2 (1) | 0 (0) | 0 (0) | 0 (0) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rkm | D | 2 (1) | 0 (0) | 0 (0) | 0 (0) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rbody | A | 9495 (22) | 51736 (49) | 97117 (99) | 128183 (251) | 121174 (172) | 125251 (257) | 129029 (359) | 133794 (575) |
| Rbody | C | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rbody | CF | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rbody | D | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rtype | A | 9856 (255) | 52097 (255) | 97478 (255) | 178911 (255) | 226613 (594) | 263338 (745) | 299884 (898) | 370185 (1013) |
| Rtype | C | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rtype | CF | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |
| Rtype | D | 2 (1) | 0 (0) | 0 (0) | 1 (1) | 1 (1) | 2 (1) | 1 (1) | 0 (0) |

### Criteria: ok, or the number of violations and the first q

| range | form | U | Rel | Abs | AbsD | S1 | Shalf | P1 | Phalf | E1 | Pos | NonNeg | Mono |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 88181 from 1.1255493 | 84303 from 1.236206 | 48390 from 3.1235352 | ok | ok | ok | ok | ok | ok | ok | ok | 1509 from 5.960828e-8 |
| Rkm | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rkm | CF | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rkm | D | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | A | 251667 from 1.1255493 | 247789 from 1.236206 | 210444 from 3.1235352 | 2184 from 4095.375 | 1569 from 4095.375 | 2971 from 2112.875 | 101873 from 519.78125 | 115931 from 255.63281 | 73 from 46390.0 | 76222 from 2112.875 | 615 from 11589.0 | 13123 from 5.960828e-8 |
| Rbody | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | CF | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | D | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rtype | A | 2078058 from 1.1255493 | 2074180 from 1.236206 | 1342686 from 3.1235352 | 1062319 from 4095.375 | 1930 from 4095.375 | 3332 from 2112.875 | 162346 from 519.78125 | 221288 from 255.63281 | 434 from 46390.0 | 1902252 from 2112.875 | 1060389 from 11589.0 | 19598 from 5.960828e-8 |
| Rtype | C | 1048576 from 1.8446744e19 | 1048576 from 1.8446744e19 | ok | ok | ok | ok | ok | ok | ok | 1048576 from 1.8446744e19 | ok | ok |
| Rtype | CF | ok | 1545 from 2.2793145e38 | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rtype | D | 16384 from 1.7014118e38 | 16384 from 1.7014118e38 | ok | ok | ok | ok | ok | ok | ok | 16384 from 1.7014118e38 | ok | ok |

* A: 20723 of 4177920 results differ in bits from the CPU; in 0 of them the CPU has a subnormal and lavapipe 0
* C: 0 of 4177920 results differ in bits from the CPU; in 0 of them the CPU has a subnormal and lavapipe 0
* CF: 49151 of 4177920 results differ in bits from the CPU; in 49151 of them the CPU has a subnormal and lavapipe 0
* D: 32767 of 4177920 results differ in bits from the CPU; in 32767 of them the CPU has a subnormal and lavapipe 0
* A: 0 of 4177920 results differ in bits from (1 + q) - sqrt(q (q + 2)) on the CPU

## Lavapipe, every 509th binary32 q

### Errors

| range | form | inputs | max ULP | max relative | max absolute | max sRGB value | max PQ value | max CIEDE2000 (grey) | negative | zero | NaN/inf | undecided ULP |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 2200929 | 1.513e4 at 63.57622 | 1.214e-3 at 98.028915 | 7.046e-6 at 63.57622 | 1.503e-2 at 98.028915 | 6.371e-2 at 98.028915 | 3.877e-3 at 63.57622 | 0 | 0 | 0 | 2 |
| Rkm | C | 2200929 | 3.000e0 at 3.1786702 | 1.673e-7 at 31.122663 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 2 |
| Rkm | CF | 2200929 | 3.000e0 at 3.1786702 | 1.673e-7 at 31.122663 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 2 |
| Rkm | D | 2200929 | 3.000e0 at 1.1409625 | 1.948e-7 at 63.385937 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 2 |
| Rbody | A | 2365388 | 9.598e8 at 2896.8616 | 6.300e1 at 16383.612 | 1.923e-3 at 16383.612 | 6.334e0 at 16383.612 | 9.307e1 at 16383.612 | 1.002e0 at 16383.612 | 0 | 78027 | 0 | 3 |
| Rbody | C | 2365388 | 3.000e0 at 3.1786702 | 1.673e-7 at 31.122663 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 3 |
| Rbody | CF | 2365388 | 3.000e0 at 3.1786702 | 1.673e-7 at 31.122663 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 3 |
| Rbody | D | 2365388 | 3.000e0 at 1.1409625 | 1.948e-7 at 63.385937 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 3 |
| Rtype | A | 4202545 | 2.659e9 at 1.8447784e19 | inf at 1.8447784e19 | inf at 1.8447784e19 | 2.550e2 at 33553410.0 | 5.938e2 at 33553410.0 | 1.000e2 at 33553410.0 | 1063068 | 847956 | 1054756 | 11 |
| Rtype | C | 4202545 | 5.201e8 at 1.8447784e19 | 1.000e0 at 1.8447784e19 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 1054756 | 0 | 11 |
| Rtype | CF | 4202545 | 8.388e6 at 4.2536366e37 | 1.000e0 at 4.2536366e37 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 49442 | 0 | 11 |
| Rtype | D | 4202545 | 8.388e6 at 4.2536366e37 | 1.000e0 at 4.2536366e37 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 49442 | 0 | 11 |

### Codes: inputs whose code differs from that of the real value (largest difference)

| range | form | srgb8 x1 | srgb8 x4 | srgb8 x16 | srgb8 x256 | pq10 x1 | pq10 x4 | pq10 x16 | pq10 x256 |
|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 86 (1) | 144 (1) | 283 (1) | 0 (0) | 329 (1) | 407 (1) | 569 (1) | 665 (1) |
| Rkm | C | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 0 (0) |
| Rkm | CF | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 0 (0) |
| Rkm | D | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 0 (0) |
| Rbody | A | 6933 (6) | 51634 (22) | 97656 (47) | 128958 (166) | 121938 (93) | 126146 (145) | 129982 (207) | 134687 (342) |
| Rbody | C | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 2 (1) |
| Rbody | CF | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 2 (1) |
| Rbody | D | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 1 (1) |
| Rtype | A | 11093 (255) | 55794 (255) | 101816 (255) | 183924 (255) | 232038 (669) | 265240 (823) | 301845 (975) | 372472 (1017) |
| Rtype | C | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 2 (1) |
| Rtype | CF | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 2 (1) |
| Rtype | D | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 1 (1) |

### Criteria: ok, or the number of violations and the first q

| range | form | U | Rel | Abs | AbsD | S1 | Shalf | P1 | Phalf | E1 | Pos | NonNeg | Mono |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 90997 from 0.73450977 | 87387 from 0.98589677 | 50668 from 1.2427794 | ok | ok | ok | ok | ok | ok | ok | ok | 1736 from 5.960725e-8 |
| Rkm | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rkm | CF | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rkm | D | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | A | 255451 from 0.73450977 | 251839 from 0.98589677 | 213677 from 1.2427794 | 44 from 4095.0496 | 44 from 4095.0496 | 837 from 2896.8616 | 102447 from 510.04355 | 116713 from 255.47664 | 1 from 16383.612 | 78027 from 2896.8616 | ok | 10360 from 5.960725e-8 |
| Rbody | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | CF | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | D | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rtype | A | 2092608 from 0.73450977 | 2088996 from 0.98589677 | 1354640 from 1.2427794 | 1067272 from 4095.0496 | 4204 from 4095.0496 | 4997 from 2896.8616 | 167220 from 510.04355 | 226730 from 255.47664 | 4161 from 16383.612 | 1911024 from 2896.8616 | 1063068 from 16781860.0 | 20731 from 5.960725e-8 |
| Rtype | C | 1054756 from 1.8447784e19 | 1054756 from 1.8447784e19 | ok | ok | ok | ok | ok | ok | ok | 1054756 from 1.8447784e19 | ok | ok |
| Rtype | CF | 49442 from 4.2536366e37 | 49442 from 4.2536366e37 | ok | ok | ok | ok | ok | ok | ok | 49442 from 4.2536366e37 | ok | ok |
| Rtype | D | 49442 from 4.2536366e37 | 49442 from 4.2536366e37 | ok | ok | ok | ok | ok | ok | ok | 49442 from 4.2536366e37 | ok | ok |

## CPU, every 509th binary32 q

### Errors

| range | form | inputs | max ULP | max relative | max absolute | max sRGB value | max PQ value | max CIEDE2000 (grey) | negative | zero | NaN/inf | undecided ULP |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 2200929 | 1.980e4 at 63.71214 | 1.643e-3 at 94.69311 | 9.219e-6 at 63.71214 | 2.062e-2 at 94.69311 | 8.683e-2 at 94.69311 | 5.072e-3 at 63.71214 | 0 | 0 | 0 | 2 |
| Rkm | C | 2200929 | 3.000e0 at 3.1786702 | 1.673e-7 at 31.122663 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 2 |
| Rkm | CF | 2200929 | 3.000e0 at 3.1786702 | 1.673e-7 at 31.122663 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 2 |
| Rkm | D | 2200929 | 3.000e0 at 1.1409625 | 1.948e-7 at 63.385937 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 2 |
| Rbody | A | 2365388 | 1.924e9 at 23189.111 | 1.558e3 at 99623.445 | 7.818e-3 at 92930.89 | 2.159e1 at 99579.7 | 1.722e2 at 99579.7 | 4.164e0 at 99579.7 | 391 | 76278 | 0 | 3 |
| Rbody | C | 2365388 | 3.000e0 at 3.1786702 | 1.673e-7 at 31.122663 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 3 |
| Rbody | CF | 2365388 | 3.000e0 at 3.1786702 | 1.673e-7 at 31.122663 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 3 |
| Rbody | D | 2365388 | 3.000e0 at 1.1409625 | 1.948e-7 at 63.385937 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 3 |
| Rtype | A | 4202545 | 2.659e9 at 1.8447784e19 | inf at 1.8447784e19 | inf at 1.8447784e19 | 2.550e2 at 33553410.0 | 5.938e2 at 33553410.0 | 1.000e2 at 33553410.0 | 1062428 | 846061 | 1054756 | 11 |
| Rtype | C | 4202545 | 5.201e8 at 1.8447784e19 | 1.000e0 at 1.8447784e19 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 1054756 | 0 | 11 |
| Rtype | CF | 4202545 | 3.000e0 at 3.1786702 | 7.124e-7 at 3.3983553e38 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 0 | 0 | 11 |
| Rtype | D | 4202545 | 2.097e6 at 1.701441e38 | 1.000e0 at 1.701441e38 | 1.338e-7 at 3.1275675e-7 | <1e-3 | <1e-3 | <1e-3 | 0 | 16481 | 0 | 11 |

### Codes: inputs whose code differs from that of the real value (largest difference)

| range | form | srgb8 x1 | srgb8 x4 | srgb8 x16 | srgb8 x256 | pq10 x1 | pq10 x4 | pq10 x16 | pq10 x256 |
|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 94 (1) | 164 (1) | 297 (1) | 0 (0) | 340 (1) | 431 (1) | 571 (1) | 688 (1) |
| Rkm | C | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 0 (0) |
| Rkm | CF | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 0 (0) |
| Rkm | D | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 0 (0) |
| Rbody | A | 9131 (22) | 53000 (49) | 98656 (99) | 129708 (251) | 122575 (172) | 126990 (257) | 130675 (359) | 135394 (575) |
| Rbody | C | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 2 (1) |
| Rbody | CF | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 2 (1) |
| Rbody | D | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 1 (1) |
| Rtype | A | 14468 (255) | 58337 (255) | 103993 (255) | 185389 (255) | 233018 (669) | 266079 (823) | 302538 (975) | 373179 (1017) |
| Rtype | C | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 2 (1) |
| Rtype | CF | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 2 (1) |
| Rtype | D | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 2 (1) | 3 (1) | 5 (1) | 1 (1) |

### Criteria: ok, or the number of violations and the first q

| range | form | U | Rel | Abs | AbsD | S1 | Shalf | P1 | Phalf | E1 | Pos | NonNeg | Mono |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm | A | 92609 from 0.4297765 | 89231 from 0.74397546 | 52722 from 1.2374398 | ok | ok | ok | ok | ok | ok | ok | ok | 2587 from 5.960725e-8 |
| Rkm | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rkm | CF | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rkm | D | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | A | 257063 from 0.4297765 | 253683 from 0.74397546 | 215748 from 1.2374398 | 2108 from 4095.0496 | 1717 from 4095.0496 | 2828 from 2047.0629 | 103155 from 511.0377 | 117598 from 255.02617 | 333 from 16383.612 | 76669 from 2047.6842 | 391 from 11596.328 | 14050 from 5.960725e-8 |
| Rbody | C | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | CF | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rbody | D | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rtype | A | 2094220 from 0.4297765 | 2090840 from 0.74397546 | 1355510 from 1.2374398 | 1069482 from 4095.0496 | 7054 from 4095.0496 | 8165 from 2047.0629 | 168604 from 511.0377 | 227958 from 255.02617 | 5670 from 16383.612 | 1908489 from 2047.6842 | 1062428 from 11596.328 | 23886 from 5.960725e-8 |
| Rtype | C | 1054756 from 1.8447784e19 | 1054756 from 1.8447784e19 | ok | ok | ok | ok | ok | ok | ok | 1054756 from 1.8447784e19 | ok | ok |
| Rtype | CF | ok | 1553 from 2.2867975e38 | ok | ok | ok | ok | ok | ok | ok | ok | ok | ok |
| Rtype | D | 16481 from 1.701441e38 | 16481 from 1.701441e38 | ok | ok | ok | ok | ok | ok | ok | 16481 from 1.701441e38 | ok | ok |

* A: 53456 of 4202545 results differ in bits from the CPU; in 0 of them the CPU has a subnormal and lavapipe 0
* C: 0 of 4202545 results differ in bits from the CPU; in 0 of them the CPU has a subnormal and lavapipe 0
* CF: 49442 of 4202545 results differ in bits from the CPU; in 49442 of them the CPU has a subnormal and lavapipe 0
* D: 32961 of 4202545 results differ in bits from the CPU; in 32961 of them the CPU has a subnormal and lavapipe 0
* A: 0 of 4202545 results differ in bits from (1 + q) - sqrt(q (q + 2)) on the CPU

| path | form | results | max absolute | > 3.035e-4 | max sRGB value | > 0.5 | sRGB codes off by 0 / 1 / 2+ (max) | max PQ value | > 0.5 | PQ codes off by 0 / 1 / 2+ (max) | max CIEDE2000 | > 1 | negative | NaN | undecided inputs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| M2 | A lavapipe (380914 results differ in bits) | 3145728 | 2.798e-5 | 0 | 0.0266 | 0 | 3145438 / 290 / 0 (1) | 0.0847 | 0 | 3145029 / 699 / 0 (1) | 0.0059 | 0 | 0 | 0 | 0 |
| M2 | A CPU | 3145728 | 3.568e-5 | 0 | 0.0339 | 0 | 3145424 / 304 / 0 (1) | 0.1110 | 0 | 3144996 / 732 / 0 (1) | 0.0082 | 0 | 0 | 0 | 0 |
| M2 | C lavapipe (0 results differ in bits) | 3145728 | 6.841e-7 | 0 | 0.0000 | 0 | 3145726 / 2 / 0 (1) | 0.0000 | 0 | 3145710 / 18 / 0 (1) | 0.0000 | 0 | 0 | 0 | 0 |
| M2 | C CPU | 3145728 | 6.841e-7 | 0 | 0.0000 | 0 | 3145726 / 2 / 0 (1) | 0.0000 | 0 | 3145710 / 18 / 0 (1) | 0.0000 | 0 | 0 | 0 | 0 |
| M2 | CF lavapipe (0 results differ in bits) | 3145728 | 6.841e-7 | 0 | 0.0000 | 0 | 3145726 / 2 / 0 (1) | 0.0000 | 0 | 3145710 / 18 / 0 (1) | 0.0000 | 0 | 0 | 0 | 0 |
| M2 | CF CPU | 3145728 | 6.841e-7 | 0 | 0.0000 | 0 | 3145726 / 2 / 0 (1) | 0.0000 | 0 | 3145710 / 18 / 0 (1) | 0.0000 | 0 | 0 | 0 | 0 |
| B1 | A lavapipe (324946 results differ in bits) | 3145728 | 3.899e-3 | 336 | 12.6405 | 7979 | 3081306 / 64086 / 336 (13) | 133.4048 | 1421291 | 1674632 / 189669 / 1281427 (134) | 7.4312 | 18 | 0 | 0 | 0 |
| B1 | A CPU | 3145728 | 7.818e-3 | 25349 | 21.5863 | 30863 | 3056208 / 69514 / 20006 (22) | 172.2650 | 1429194 | 1668352 / 189593 / 1287783 (172) | 16.0411 | 5662 | 5343 | 0 | 0 |
| B1 | C lavapipe (0 results differ in bits) | 3145728 | 1.260e-7 | 0 | 0.0000 | 0 | 3145724 / 4 / 0 (1) | 0.0000 | 0 | 3145724 / 4 / 0 (1) | 0.0000 | 0 | 0 | 0 | 0 |
| B1 | C CPU | 3145728 | 1.260e-7 | 0 | 0.0000 | 0 | 3145724 / 4 / 0 (1) | 0.0000 | 0 | 3145724 / 4 / 0 (1) | 0.0000 | 0 | 0 | 0 | 0 |
| B1 | CF lavapipe (0 results differ in bits) | 3145728 | 1.260e-7 | 0 | 0.0000 | 0 | 3145724 / 4 / 0 (1) | 0.0000 | 0 | 3145724 / 4 / 0 (1) | 0.0000 | 0 | 0 | 0 | 0 |
| B1 | CF CPU | 3145728 | 1.260e-7 | 0 | 0.0000 | 0 | 3145724 / 4 / 0 (1) | 0.0000 | 0 | 3145724 / 4 / 0 (1) | 0.0000 | 0 | 0 | 0 | 0 |
