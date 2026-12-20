# Decoder sources

| Directory | What |
|---|---|
| `q65beacon/` | the Q65 decoder of the IC-705 / IC-9700 Q65 app (icap-sdk `apps/q65/decoder/q65beacon`), built as a plain Rust library |
| `mfsk-core/` | **mfsk-core 0.10.1** by its authors, <https://github.com/jl1nie/mfsk-core>, from crates.io, with `mfsk-core-0.10.1-icap.patch` applied (a `no_std` build of the Q65 parts and a per-row fast-fading metric). Only `src/`, `Cargo.toml` and `README.md` are kept. |
| `jtmodes/` | the JT4, JT65 and PI4 decoders: JT4 and PI4 are Rust ports of icap-sdk's C decoders, JT65 uses `mfsk-core`'s Reed-Solomon code |

All are GPL-3.0-or-later (see `../LICENSE`).
