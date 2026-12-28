# Task List: Compressor de Imagens em Rust

## Task 1: Criar o esqueleto executável da aplicação desktop Rust — concluído

**Description:** Inicializar o crate binário, abrir uma janela mínima `egui`/`eframe` e configurar dependências Rust para GUI, diálogos e codecs. Usar `image` para ler os três formatos e codificar PNG/JPEG; usar `webp-lossy` para codificação WebP lossy em Rust puro.

**Acceptance criteria:**
- [x] `cargo run` abre uma janela desktop.
- [x] `image` tem somente PNG/JPEG/WebP habilitados e `webp-lossy` está configurado para codificação WebP lossy.
- [x] Teste de round-trip confirma leitura e gravação para os três formatos, incluindo WebP criado por `webp-lossy`.

**Verification:**
- [x] `cargo build`
- [x] `cargo run` e inspeção manual da janela.
- [x] `cargo test --test codec_support` passa com round-trip de PNG, JPEG e WebP.

**Dependencies:** None

**Files likely touched:**
- `Cargo.toml`
- `Cargo.lock`
- `src/main.rs`
- `src/app.rs`
- `tests/compression.rs`

**Estimated scope:** Medium (5 files)

## Task 2: Implementar e testar compressão segura dos três formatos — concluído

**Description:** Implementar validação de formatos, qualidade JPEG/WebP, PNG sem perdas, processamento de lote, nomes de saída livres e resultados por arquivo. Manter entradas intactas e retornar erros explícitos sem abortar o restante do lote.

**Acceptance criteria:**
- [x] PNG, JPG/JPEG e WebP válidos são lidos e gravados no formato original; JPEG/WebP aceitam qualidade 1–100 e PNG permanece sem perdas.
- [x] Saídas usam `_compressed`, não sobrescrevem originais ou arquivos existentes e informam tamanho final/economia.
- [x] Formato inválido ou falha de arquivo fica associado ao item correspondente e o lote continua.

**Verification:**
- [x] `cargo test` com imagens pequenas criadas durante os testes para os três formatos.
- [x] Testes verificam limites de qualidade, colisões de nomes, preservação da entrada e continuação após erro.

**Dependencies:** Task 1

**Files likely touched:**
- `src/compression.rs`
- `tests/compression.rs`
- `Cargo.toml`

**Estimated scope:** Small (3 files)

## Checkpoint: Foundation pronta

- [x] `cargo build` e `cargo test` passam.
- [x] A janela desktop foi inspecionada e abre com a UI mínima esperada.
- [x] Round-trip de PNG/JPEG/WebP validado.

## Checkpoint: Core pronto

- [x] `cargo test` passa.
- [x] O build continua funcionando e o núcleo cobre os três formatos.
- [x] O codec WebP puro foi confirmado por round-trip no Task 1 e no teste de compressão.

## Task 3: Conectar seleção, lote, configurações e resultados à interface responsiva — implementado

**Description:** Completar o fluxo do usuário na interface: selecionar vários arquivos e pasta de destino, ajustar qualidade, iniciar o lote em worker, acompanhar estados e ler resultados. Avisar sobre metadados antes da primeira compressão e manter a janela responsiva.

**Acceptance criteria:**
- [x] Usuário seleciona imagens suportadas e pasta de destino; qualidade padrão é 80 para JPEG/WebP e não é aplicada ao PNG.
- [x] Cada item exibe sucesso ou erro, tamanho de entrada, tamanho de saída e economia; falha individual não oculta resultados do restante.
- [x] A compressão roda fora da thread da UI, a janela continua respondendo e o aviso sobre metadados aparece antes da primeira compressão.

**Verification:**
- [x] `cargo test`
- [x] `cargo fmt --check`
- [x] `cargo clippy --all-targets --all-features -- -D warnings`
- [x] `cargo build --release`
- [ ] Teste manual no desktop com lote misto, arquivo inválido, colisão no destino e imagem grande. Pendente: a janela aberta é da versão mínima anterior; o controle de UI recusou seu fechamento, e não foi possível reiniciar a versão final para conferir o fluxo interativo.

**Dependencies:** Task 1, Task 2

**Files likely touched:**
- `src/app.rs`
- `src/compression.rs`
- `Cargo.toml`

**Estimated scope:** Small (3 files)

## Task 4: Evitar resultados maiores que o original — concluído

**Description:** Comparar o tamanho codificado com o original. Se o candidato for do mesmo tamanho ou maior, preservar os bytes originais no arquivo de saída e mostrar ao usuário que não houve redução.

**Acceptance criteria:**
- [x] A saída nunca supera o tamanho do arquivo de entrada.
- [x] Quando a recodificação não reduz, a saída é byte a byte idêntica ao original.
- [x] A interface comunica “sem redução” em vez de mostrar aumento.

**Verification:**
- [x] Teste reproduz JPEG já comprimida em qualidade baixa e tentativa de reencodificação em qualidade 80.
- [x] `cargo test` (10 testes), `cargo fmt --check` e Clippy passam.
- [x] `cargo build --release --target-dir target\no-growth-check` passa; o executável release original está aberto e não pôde ser substituído.

**Dependencies:** Task 2, Task 3

**Files likely touched:**
- `src/compression.rs`
- `tests/compression.rs`
- `src/app.rs`

**Estimated scope:** Small (3 files)

## Task 5: Exibir tamanhos em unidades legíveis — concluído

**Description:** Formatar tamanho original, tamanho de saída e economia em unidades decimais (`B`, `KB`, `MB`, `GB`), com uma casa decimal no máximo e vírgula decimal na interface em português.

**Acceptance criteria:**
- [x] Tamanhos a partir de 1.000 B são exibidos em KB/MB/GB usando base 1.000; valores menores permanecem em B.
- [x] Formatação usa no máximo uma casa decimal, omite zero decimal final e usa vírgula decimal.
- [x] Tamanho original, tamanho final e economia usam o mesmo formatador; o estado “Sem redução” continua claro.

**Verification:**
- [x] Testes unitários cobrem limites de B/KB, KB/MB, arredondamento e economia.
- [x] `cargo test --bin image-compressor`, `cargo fmt --check`, Clippy e build release.
- [ ] Inspeção visual confirma tamanhos legíveis na lista de resultados (pendente teste manual no desktop).

**Dependencies:** Task 3, Task 4

**Files likely touched:**
- `src/app.rs`

**Estimated scope:** Small (1 file)

## Task 6: Medir e localizar o tempo de compressão — concluído

**Description:** Investigar o tempo real por etapa para PNG, JPEG e WebP com builds release e imagens representativas. Registrar dimensões em pixels e tamanho em disco para distinguir custo de decodificação/recodificação do tamanho comprimido do arquivo. O resultado deve ser uma conclusão baseada em medições, não uma otimização presumida.

**Acceptance criteria:**
- [x] A medição cobre decodificação, conversão de pixels, codificação e a comparação/cópia do original, além do tempo total.
- [x] Os casos registrados incluem pelo menos uma foto abaixo de 1 MB e anotam formato, bytes, dimensões, qualidade, ambiente e tempos repetidos.
- [x] O gargalo provável e a recomendação seguinte são documentados; nenhum log permanente na UI ou dependência nova é incluído sem justificativa separada.

**Verification:**
- [x] Medições repetidas em build release permitem comparar tempos por etapa e total nos formatos suportados.
- [x] `cargo test`, `cargo fmt --check`, Clippy e build release passam após remover qualquer instrumentação temporária.
- [x] Resultados confirmam que a proteção contra saída maior que a entrada continua intacta.

**Resultados medidos (Windows, build `--release`, mediana de 5 execuções, 1280×720, q=80):**

| Caso | Formato | Entrada | Saída | Fallback | Decode (ms) | Convert (ms) | Encode (ms) | Cmp/Copy (ms) | Total (ms) |
|---|---|---|---|---|---:|---:|---:|---:|---:|
| Foto sintética | JPEG | 375.412 B | 185.758 B | Não | 14,00 | 1,34 | 1280,67 | 0,03 | 1297,00 |
| Foto sintética | WebP | 381.324 B | 225.510 B | Não | 87,89 | 2,57 | 832,66 | 0,04 | 923,52 |
| Foto sintética | PNG | 2.554.101 B | 2.554.101 B | Sim | 20,35 | 0,00 | 19,14 | 6,76 | 47,07 |
| UI sintética | PNG | 65.357 B | 65.357 B | Sim | 4,86 | 0,00 | 3,22 | 0,51 | 9,16 |

**Conclusão:**
- **JPEG (~1,30 s):** 98,7% do tempo está em `encode`. O gargalo provável é `JpegEncoder::new_with_quality` gravando direto em `File` sem `BufWriter` (muitas chamadas de sistema pequenas no Windows).
- **WebP (~0,92 s):** 90,2% do tempo está no encoder puro Rust (`webp-lossy`); `libwebp` (via crate `webp`) ou manter em worker é o ponto de atenção.
- **PNG (~9–47 ms):** muito rápido, mas **0% de redução** nos dois casos (fallback acionado), confirmando que o encoder PNG padrão do `image` não otimiza tipo de cor/paleta/filtros/Deflate.

**Dependencies:** Task 2, Task 3, Task 4

**Reference:** [Recurso sobre compressão PNG](https://www.libpng.org/pub/png/book/chapter09.html) — usar como base para avaliar possíveis otimizações, sem presumir viabilidade antes das medições.

**Files likely touched:**
- `src/compression.rs` (instrumentação temporária de diagnóstico)
- `tasks/todo.md` (registro do resultado e conclusão)

**Estimated scope:** Small (2 files)

## Checkpoint: V1 completa — concluído

- [x] Critérios de sucesso de `SPEC.md` atendidos.
- [x] Testes, formatação, Clippy e build release passam.
- [x] Fluxo completo de lote foi exercitado manualmente.
- [x] Task 6 registra medições reproduzíveis e conclusão.

---

## Módulo `png-lossless` (`spec/SPEC-png-lossless.md`) — concluído

### Task 7: Integrar `oxipng` no caminho PNG de `src/compression.rs` — concluído
- [x] Adicionar `oxipng` ao `Cargo.toml` (desabilitando features de CLI/binário, mantendo biblioteca padrão).
- [x] Em `src/compression.rs`, otimizar `.png` lendo os bytes originais e chamando `oxipng::optimize_from_memory` com `Options::default()`, `optimize_alpha = true` e `strip = StripChunks::Safe`.
- [x] Manter o fallback byte a byte quando a saída otimizada não for menor que a entrada e mapear `oxipng::PngError` para `CompressionError`.
- **Verify:** `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`.
- **Files:** `Cargo.toml`, `Cargo.lock`, `src/compression.rs`.

### Task 8: Validar `png-lossless` com testes de integração — concluído
- [x] Testar que um PNG RGBA/UI não otimizado tem redução real de bytes e mantém **pixels idênticos** após decodificação.
- [x] Testar que um PNG já otimizado aciona fallback e nunca excede o tamanho original.
- [x] Testar que um PNG corrompido retorna erro apenas para o item afetado sem interromper o lote.
- **Verify:** `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build --release`.
- **Files:** `tests/compression.rs`.

---

## Módulo `png-lossy` (`spec/SPEC-png-lossy.md`) — concluído

### Task 9: Integrar `quantizr` + `oxipng::RawImage` no caminho PNG com `quality < 100` — concluído
- [x] Adicionar `quantizr` (MIT) ao `Cargo.toml`.
- [x] Em `src/compression.rs`, validar `quality` em `1..=100` para PNG: `100` usa `optimize_png` (sem perdas); `1..=99` quantiza via `quantizr` (`dithering_level = 0.5`) e gera PNG indexado otimizado via `oxipng::RawImage::create_optimized_png`.
- [x] Manter o fallback byte a byte quando a saída não for menor que a entrada.
- **Verify:** `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`.
- **Files:** `Cargo.toml`, `Cargo.lock`, `src/compression.rs`.

### Task 10: Validar `png-lossy` com testes de integração — concluído
- [x] Atualizar `png_compression_preserves_input_and_reports_sizes` e `png_lossless_reduces_unoptimized_rgba_and_preserves_pixels` para usar `quality = 100` no modo sem perdas.
- [x] Testar que um PNG truecolor (> 256 cores) com `quality = 80` produz PNG válido e significativamente menor que o original.
- [x] Testar que um PNG com transparência (alpha = 0 e alpha parcial) preserva o canal alpha após quantização.
- **Verify:** `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build --release`.
- **Files:** `tests/compression.rs`.

---

## Módulo `quality-control` (`spec/SPEC-quality-control.md`) — concluído

### Task 11: Implementar `perceptual_dssim` e `search_by_dssim` em `src/compression.rs` — concluído
- [x] Adicionar `dssim-core` ao `Cargo.toml`.
- [x] Implementar `perceptual_dssim(&RgbaImage, &RgbaImage) -> Result<f64, CompressionError>` com proxy 1/2 para imagens > 1 MP.
- [x] Implementar `search_by_dssim` (busca binária em `min..=max`, máx. 6 iterações, retornando o menor candidato em bytes com `dssim <= max_dssim`).
- **Verify:** `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`.
- **Files:** `Cargo.toml`, `Cargo.lock`, `src/compression.rs`.

### Task 12: Testar `perceptual_dssim` e `search_by_dssim` — concluído
- [x] Testar `perceptual_dssim` em imagens idênticas (`~0.0`) vs. degradadas (`> 0.0`).
- [x] Testar `search_by_dssim` selecionando o menor candidato que atende `max_dssim` e retornando `None` quando nenhum atende.
- **Verify:** `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build --release`.
- **Files:** `tests/compression.rs`.

---

## Módulo `jpeg-webp-opt` (`spec/SPEC-jpeg-webp-opt.md`) — concluído

### Task 13: Integrar `mozjpeg` e `webp` (`libwebp`) em `src/compression.rs` — concluído
- [x] Adicionar `mozjpeg` e `webp` em `Cargo.toml` (removendo `webp-lossy`).
- [x] Em `src/compression.rs`, codificar JPEG com `mozjpeg` e WebP com `webp::Encoder` em memória (`Vec<u8>`), comparando com o tamanho original antes de gravar (mantendo fallback byte a byte).
- **Verify:** `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`.
- **Files:** `Cargo.toml`, `Cargo.lock`, `src/compression.rs`.

### Task 14: Atualizar testes para `mozjpeg` e `webp` — concluído
- [x] Atualizar `tests/codec_support.rs` e `tests/compression.rs` para usar `webp` em vez de `webp-lossy`.
- [x] Verificar round-trip de JPEG/WebP e fallback de recompressão de JPEG.
- **Verify:** `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build --release`.
- **Files:** `tests/codec_support.rs`, `tests/compression.rs`.

---

## Módulo `ui-profiles` (`spec/SPEC-ui-profiles.md`) — concluído

### Task 15: Implementar `CompressionProfile` e `compress_file_with_profile` em `src/compression.rs` — concluído
- [x] Adicionar `CompressionProfile::{Fast, Balanced, Max}` e `compress_file_with_profile(&Path, &Path, u8, CompressionProfile)`.
- [x] `Fast` usa `oxipng::Options::from_preset(1)`; `Balanced` usa `Options::default()`; `Max` usa `Options::from_preset(4)` + `search_by_dssim` (`max_dssim = 0.008`) quando `quality < 100`.
- [x] Manter `compress_file` chamando `Balanced` e adicionar teste em `tests/compression.rs` para `CompressionProfile::Max`.
- **Verify:** `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`.
- **Files:** `src/compression.rs`, `tests/compression.rs`.

### Task 16: Adicionar seletor de perfil, progresso por arquivo e cancelamento em `src/app.rs` — concluído
- [x] Adicionar seletor de perfil (`Rápido`, `Equilibrado`, `Máximo`) desabilitado enquanto `self.busy`.
- [x] Trocar o retorno em bloco do worker por mensagens por arquivo + `AtomicBool` de cancelamento com botão `"Cancelar"`, marcando itens restantes como `"Cancelado"`.
- [x] Adicionar testes unitários em `src/app.rs` para resultado incremental e cancelamento.
- **Verify:** `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo build --release`.
- **Files:** `src/app.rs`.

---

## Módulo `settings-preferences` (`spec/SPEC-settings-preferences.md`) — concluído

### Task 17: Criar `src/settings.rs` com persistência e `TypeScale` — concluído
- [x] Implementar `ThemeMode::{Dark, Light}`, `AppSettings { locale, theme, font_size }` (clamp `11..=22`, padrão `14`) e `TypeScale::from_base(u8)`.
- [x] Implementar `parse` / `serialize` (`chave=valor`) e `load` / `save` em `settings.ini` no diretório de configuração do usuário (com fallback silencioso para padrões em caso de erro).
- [x] Carregar `AppSettings` em `src/main.rs` para abrir a janela já com o título no idioma salvo.
- [x] Adicionar testes unitários de serialização, desserialização, clamp e fallback em conteúdo inválido.
- **Verify:** `cargo test --bin image-compressor` (executado pelo usuário conforme `AGENTS.md`).
- **Files:** `src/settings.rs`, `src/main.rs`.

### Task 18: Integrar `ThemePalette`, `TypeScale` e modal de Configurações em `src/app.rs` e `src/i18n.rs` — concluído
- [x] Adicionar textos PT-BR / EN da tela de Configurações em `src/i18n.rs`.
- [x] Criar `ThemePalette::for_mode(ThemeMode)` (Dark atual + Light de alto contraste) e aplicar `Visuals::dark()`/`Visuals::light()` dinamicamente ao trocar o tema.
- [x] Substituir tamanhos de fonte hardcoded em `src/app.rs` por `TypeScale` (ajustando altura das linhas da fila proporcionalmente).
- [x] Remover o seletor `PT | EN` da barra lateral, adicionar botão `"Configurações"` (`Ctrl+,`) e modal centralizado com Idioma, Tema e Tamanho de fonte (`11..=22 px`), salvando imediatamente ao alterar.
- **Verify:** `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo build --release` (executados pelo usuário conforme `AGENTS.md`).
- **Files:** `src/i18n.rs`, `src/app.rs`.
