# `spacewar_raw`

`no_std` + `alloc`. Lightweight raw-dot `Display` + `Framebuffer`
proxy — the alternative to `spacewar_phosphor` when CRT simulation
is not needed.

## Rendering model

Each `plot()` deposits a **5-pixel cross** (centre + 4 cardinal
neighbours at half intensity). No bloom halo, no fade persistence,
no trails — `begin_frame()` clears every pixel that was written
during the previous frame, using a sparse dirty list.

## Sparse clear

Rather than zeroing all 921 600 pixels every frame, the display
tracks which pixel indices were written. `begin_frame()` clears only
those (~6 000 typical), then empties the list. This is ~150× faster
than a full buffer scan.

## Comparison with `spacewar_phosphor`

|                       | `spacewar_phosphor` | `spacewar_raw`   |
|-----------------------|---------------------|------------------|
| Bloom                 | 9×9 = 81 pixels     | cross = 5 pixels |
| Persistence           | P7 bicouche fade    | none             |
| Trails                | yes (amber decay)   | no               |
| `begin_frame()` cost  | fade ~80K pixels    | clear ~6K pixels |
| Tint support          | yes                 | yes              |
| `no_std`              | yes                 | yes              |

## License

CC0 1.0 Universal (public domain).
