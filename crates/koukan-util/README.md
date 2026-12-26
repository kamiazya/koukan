# koukan-util

Small tools that belong to no particular field. Each is a feature, and none is on by default. No dependencies, no `unsafe`.

| Feature | Contents |
|---|---|
| `rng` | Seeded pseudo-random numbers (`xoshiro128++`, seeded by `SplitMix64`) and functions that scatter indices. The same seed gives the same sequence everywhere. Not for cryptography |
| `units` | Unit types: angles, bearings, lengths, speed, temperature, times, shares. Mixing them up is a compile error, and the operators give the bits of the same expression on plain numbers |
| `digest` | Digests of state (FNV-1a), to check that the same input gave the same behaviour |
| `density` | Checks that a property-based test produced enough of each kind of input. For `dev-dependencies` |

```rust
use koukan_util::rng::{Rng, unit_of};

let mut rng = Rng::new(42);
let a = rng.next_f32();
assert!((0.0..1.0).contains(&a));
assert_eq!(unit_of(7), unit_of(7));
```

## License

AGPL-3.0-only.
