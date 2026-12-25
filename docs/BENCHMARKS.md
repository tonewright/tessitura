# How fast Tessitura is

**Status:** record, 2026-12-25. What decoding and folding a texture costs, beside other decoders, how it was measured, and what was not.

`cargo run --release -p tessitura-encode --example speed -- <file.dds>...` prints these for files of your own: the median
of nine runs each, on one thread and on every core.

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

**Not measured**: an AMD or an ARM processor, a second machine, and the other formats beside another library.
