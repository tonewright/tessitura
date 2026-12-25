# How fast Tessitura is

**Status:** record, 2026-12-25. What decoding and folding a texture costs, beside other decoders, how it was measured, and what was not.

Two programs print these, the median of nine runs each:

- `cargo run --release -p tessitura-encode --example speed` for every format and rule, on one thread and on every core, of
  a picture it makes; with `-- <file.dds>...`, of files of your own.
- `cargo run --release --manifest-path tools/rivals/Cargo.toml` for the same picture beside two other decoders, on one
  thread, with how many texels differ.

## 2026-12-25: every format, and every rule

A made picture of 4096², on one desktop with an Intel processor, pinned to its fast cores at a high priority beside other
work. Into a buffer kept, on one thread, in millions of texels a second; the median of five runs of the program, which
moved by a fifth between them.

| Format | Tessitura | `dds` 0.2.0 | `bcdec_rs` 0.2 | Tessitura before its kernels |
| :--- | ---: | ---: | ---: | ---: |
| BC1 | **3,150** | 1,160 | 1,460 | 830 |
| BC2 | **3,090** | 980 | 1,100 | 560 |
| BC3 | **2,850** | 750 | 1,060 | 490 |
| BC4 | **3,090** | 1,300 | – | 770 |
| BC5 | **2,750** | 660 | – | 470 |
| BC4 signed | **2,490** | 1,250 | – | 170 |
| BC5 signed | **1,290** | 630 | – | 91 |
| BC6H | **690** | 160 | – | 41 |
| BC7 | **1,870** | 820 | 220 | 1,130 |
| RGBA8, a copy | 2,330 | **3,230** | – | 1,870 |
| BGRA8 | **1,800** | 1,230 | – | 1,290 |
| RGBA half floats | **1,270** | 260 | – | 197 |
| RGBA16 | 970 | 970 | – | 630 |
| RG16 | **1,720** | 1,070 | – | 1,350 |
| RG16 signed | **1,470** | 890 | – | 1,170 |
| RG8 | **2,740** | 1,490 | – | 2,020 |
| R11G11B10 | **1,850** | 300 | – | 196 |
| R8 | **2,980** | 2,460 | – | 2,500 |

The last column was taken at a slower clock: BC7, which did not change, reads 1,130 there and 1,870 here. Old and new
builds by turns gave 3 to 5 times for BC1 to BC5, 10 for BC6H, 5 for half floats and 7 for R11G11B10. RGBA8 is copied
a band at a time, which one long copy beats.

The texels equal the `dds` crate's in every format but BC4, R8 and the three signed ones, which it reads otherwise by
choice: one channel as grey, and signed values spread over the byte.

On every core the formats wait on memory: 5,700 to 6,500 for BC1 to BC5 and BC7, before and after, and BC6H went from
495 to 4,300.

| Every level below 4096² by a rule | One thread before | One thread |
| :--- | ---: | ---: |
| Mean | 170 ms | **22 ms** |
| Colour in linear light | 215 ms | **80 ms** |
| Alpha with its colour | 230 ms | **115 ms** |
| Coverage | 236 ms | **96 ms** |
| Normals | 315 ms | **103 ms** |
| The commonest value | 210 ms | **51 ms** |

Blocks of random bytes, which hold every mode, take longer than a picture's:

| A 256² thumbnail of a 4096² file with one level, every core | Before | Now |
| :--- | ---: | ---: |
| BC1 | 24 ms | **3 ms** |
| BC7 | 25 ms | **5 ms** |
| BC6H | 44 ms | **7 ms** |

**Not measured**: an AMD or an ARM processor, and a second machine. On ARM every plain decoder runs, near the
`bcdec_rs` column and the last one.

## 2026-12-24: BC7, and a small level

Seven BC7 textures made for a game, most 4096², on one desktop with an Intel processor, pinned to its fast cores beside other
work, its clock moving: the kept buffer's runs on one thread lie between 1,340 and 2,280. Decoding is in millions of
texels a second.

| BC7 decoded | One thread | Every core |
| :--- | ---: | ---: |
| Tessitura, into a buffer kept | **1,670** | **6,360** |
| Tessitura, into a new buffer each time | 604 | 1,430 |
| The `dds` crate | 803 | not offered in the call tried |
| `bcdec_rs`, Tessitura's plain version | 210 | 1,261 |
| `texture2ddecoder` | 59 | not tried |

| A 4096² BC7 texture folded to 256², colour in linear light | One thread | Every core |
| :--- | ---: | ---: |
| `reduced`, in bands | **22.5 ms** | **3.1 ms** |
| Decoded whole by `bcdec_rs`, then folded | 108 ms | 14.8 ms |

Folding holds one band a thread: 4.5 MB in all for this texture on 32 threads.

**The bar**: 2,000 million texels a second for BC7 on one thread, met only at the machine's best clock, and 25 ms for the
small level, met. The kernel and the plain version gave the same texels over 463 million blocks, every mode among them.

**Not measured** then: the other formats beside another library.
