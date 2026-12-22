# Compressor de Imagens em Rust

<p align="center"><img src="./assets/image_compressor.png" width="100" height="100" alt="image compressor logo"></p>
<br/>

Aplicativo desktop local e 100% offline para reduzir o tamanho de arquivos **PNG**, **JPG/JPEG** e **WebP** sem alterar os arquivos originais.

## Features

- **PNG sem perdas (`quality = 100`):** otimização com `oxipng` (redução de tipo de cor/bit depth, limpeza de pixels transparentes, filtros adaptativos, Deflate via `libdeflater` e preservação de perfil de cor `sRGB`).
- **PNG com perdas (`quality < 100`):** quantização para paleta indexada com `quantizr` (dithering `0.5`, preservação de transparência via `tRNS`) e otimização final com `oxipng`.
- **JPEG e WebP otimizados:** codificação em memória com `mozjpeg` (trellis quantization e Huffman otimizado) e `libwebp` (`webp`).
- **Perfis de otimização na interface (`egui`/`eframe`):**
  - **Rápido:** menor tempo de processamento (`oxipng` preset 1).
  - **Equilibrado (padrão):** equilíbrio entre velocidade e redução.
  - **Máximo:** `oxipng` preset 4 + busca binária perceptual com `dssim-core` para encontrar o menor arquivo dentro da meta visual.
- **Lote responsivo e seguro:**
  - Progresso incremental por arquivo fora da thread da UI.
  - Botão **Cancelar** cooperativo (itens já concluídos são mantidos; restantes ficam marcados como *Cancelado*).
  - Nunca sobrescreve originais nem arquivos existentes no destino (gera sufixo `_compressed`).
  - Fallback byte a byte: a saída nunca fica maior que a entrada.
  - Tamanhos e economia exibidos em unidades legíveis (`B`, `KB`, `MB`, `GB`) em português.

## Pré-requisitos

- **Rust stable** (edição 2024, `rust-version = 1.95`).
- **Compilador C/C++** (no Windows: *Visual Studio Build Tools* com a carga de trabalho C++) para compilar `mozjpeg-sys`, `libwebp-sys` e `libdeflate-sys`.

## Como rodar e compilar

```bash
# Executar em modo debug
cargo run

# Executar em modo release (recomendado para uso real)
cargo run --release

# Compilar binário otimizado em target/release/
cargo build --release
```

## Testes e verificação

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
```
