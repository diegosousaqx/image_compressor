# Guainumbit

<p align="center"><img src="./assets/app_icon_128.png" width="100" height="100" alt="Guainumbit logo"></p>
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
- **Interface moderna e acessível (`egui`/`eframe`):**
  - Temas **Escuro** e **Claro**, idioma **Português (BR) / English** e tamanho de fonte configurável (`11–22 px`) persistidos em `settings.ini`.
  - Arrastar e soltar (drag-and-drop) com filtragem de formatos, ícones via `egui_material_icons`, atalhos de teclado e rótulos para leitores de tela.
  - Subpasta automática segura `/compressed` ao lado dos originais (ou pasta de destino customizada).
- **Segurança e robustez:**
  - Limites de leitura segura (100 MB por arquivo, até `16384×16384 px` e 512 MB de decodificação) e validação de *magic bytes* contra arquivos adulterados.
  - Progresso incremental por arquivo fora da thread da UI e botão **Cancelar** cooperativo.
  - Nunca sobrescreve originais nem arquivos existentes no destino (gera sufixo `_compressed`).
  - Fallback byte a byte: a saída nunca fica maior que a entrada.
  - Tamanhos e economia exibidos em unidades legíveis (`B`, `KB`, `MB`, `GB`) conforme o idioma selecionado.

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

## Estrutura do projeto

- `src/compression.rs` — motor de compressão (PNG lossless/lossy, JPEG, WebP, busca perceptual DSSIM e validações de segurança).
- `src/app/` — interface desktop modular (`mod.rs`, `theme.rs`, `sidebar.rs`, `queue.rs`, `modals.rs`).
- `src/settings.rs` — persistência de preferências (`locale`, `theme`, `font_size`).
- `src/i18n.rs` — textos e formatação em Português (BR) e Inglês.
- `STATUS.md` — rastreio do status atual e próximos passos.

## Licença

Distribuído sob a licença **GNU AGPL-3.0-or-later**. Veja [LICENSE](./LICENSE) para detalhes.
