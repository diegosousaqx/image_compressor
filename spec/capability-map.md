# Capability Map: Otimização de Compressão de Imagens

| Module id | Responsabilidade | Biblioteca principal | Depends on |
|---|---|---|---|
| `png-lossless` | PNG sem perdas (tipo de cor, bit depth, alpha=0, chunks, filtros, Deflate/Zopfli) | `oxipng` (MIT) | — |
| `png-lossy` | Quantização para paleta + dithering em PNG com perdas | `quantizr` ou `exoquant` (MIT) + `oxipng` | `png-lossless` |
| `quality-control` | Busca binária de parâmetros guiada por métrica perceptual | `ssimulacra2` ou `dssim` | `png-lossy` |
| `jpeg-webp-opt` | Otimização de JPEG (`BufWriter` + Huffman/trellis) e WebP mais rápido | `mozjpeg` / `jpeg-encoder`; `webp` (`libwebp`) | `quality-control` |
| `ui-profiles` | Perfis (`fast`/`balanced`/`max`/`ultra`), cancelamento cooperativo e relatório na GUI | `egui` (existente) | `png-lossless`, `png-lossy`, `quality-control`, `jpeg-webp-opt` |

Build order: `png-lossless` → `png-lossy` → `quality-control` → `jpeg-webp-opt` → `ui-profiles`
