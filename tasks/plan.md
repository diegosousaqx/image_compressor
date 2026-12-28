# Implementation Plan: Compressor de Imagens em Rust

Source spec: `SPEC.md`

## Overview

Construir um aplicativo desktop local com Rust, `egui`/`eframe` e codecs Rust para PNG, JPEG e WebP. A implementação será feita em fatias verificáveis: primeiro uma janela executável e validação das dependências; depois o núcleo de compressão com testes; por fim, o fluxo em lote ligado à interface sem bloquear a janela, com formatação legível dos tamanhos e diagnóstico medido do desempenho.

## Architecture Decisions

- Manter uma aplicação desktop Rust; `eframe` hospeda a interface `egui`.
- Usar `rfd` para seleção nativa de arquivos e pasta de destino, sem frontend web.
- Manter validação, criação de nomes e compressão em `src/compression.rs`; a interface apenas coleta opções e apresenta resultados.
- Executar o trabalho de compressão fora do ciclo de renderização da interface e enviar resultados por canal de mensagens.
- Preservar o formato e as entradas; gerar nomes livres com `_compressed`, sem sobrescrever arquivos existentes.
- Se a recodificação não reduzir o arquivo, copiar o original byte a byte para a saída e apresentar economia zero.
- Medir o custo por etapa antes de propor otimizações; tamanho comprimido em bytes não representa sozinho o trabalho de decodificar e recodificar a imagem.
- Habilitar somente PNG, JPEG e WebP no crate `image`; usar `webp-lossy` para WebP lossy em Rust puro, pois o encoder WebP de `image` é somente lossless.
- Confirmar no primeiro marco que WebP gerado por `webp-lossy` é lido pelo decoder `image`; manter os dois crates e versões registrados no lockfile.

## Task List

### Phase 1: Foundation
- [x] Task 1: Criar o esqueleto executável da aplicação desktop Rust

### Checkpoint: Foundation
- [x] `cargo build` e `cargo run` iniciam a aplicação em Windows.
- [x] Leitura de PNG, JPEG e WebP, gravação de PNG/JPEG e gravação WebP lossy em Rust puro passam por teste de round-trip.
- [x] Dependências e APIs escolhidas atendem à especificação.

### Phase 2: Compression Core
- [x] Task 2: Implementar e testar compressão segura dos três formatos

### Checkpoint: Compression Core
- [x] `cargo test` verifica os três formatos, validação, colisão de nomes e preservação dos originais.
- [x] Uma falha em um arquivo não impede o processamento dos demais.

### Phase 3: End-to-End UI
- [x] Task 3: Conectar seleção, lote, configurações e resultados à interface responsiva
- [x] Task 4: Evitar resultados maiores que o original
- [x] Task 5: Exibir tamanhos em unidades legíveis

### Phase 4: Performance Diagnosis
- [x] Task 6: Medir e localizar o tempo de compressão

### Checkpoint: Complete
- [x] Critérios de sucesso implementados conforme `SPEC.md`.
- [x] `cargo test`, `cargo fmt --check`, Clippy e build release passam.
- [ ] Fluxo completo foi verificado manualmente no desktop.
- [x] A investigação de desempenho registra dados reproduzíveis e uma conclusão baseada em medições.

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| WebP gerado pelo encoder puro não é lido corretamente pelo decoder selecionado | Alto: arquivos de saída inválidos | Testar round-trip WebP com `webp-lossy` e o decoder `image` no Task 1. |
| Encoder WebP puro for lento em imagens grandes | Médio: demora maior que a esperada | Executar compressão fora da UI; medir o fluxo manualmente com arquivo grande antes de concluir. |
| Processamento de imagens bloquear a janela | Alto: interface deixa de responder | Isolar o lote em worker e comunicar resultados por canal; validar manualmente com arquivo grande. |
| Tamanho comprimido ser confundido com custo de processamento | Médio: diagnóstico ou otimização inadequados | Registrar dimensões, formato e tempos de decodificação, conversão e codificação. |
| Recodificação maior que a entrada | Médio: resultado inesperado | Comparar tamanhos e copiar o original se o candidato não for menor. |
| Arquivo de destino já existente | Médio: perda de dados | Gerar nome livre e nunca sobrescrever silenciosamente. |
| Metadados não preservados | Médio: informação auxiliar pode se perder na saída | Exibir aviso antes da primeira compressão, conforme a especificação. |

## Open Questions

- Nenhuma bloqueante. Versões exatas das crates serão selecionadas durante o Task 1, após confirmar os formatos suportados e a compatibilidade Rust.

---

## Delta Plan: `png-lossless`

Source spec: `spec/SPEC-png-lossless.md`

### Overview
Integrar `oxipng` em `src/compression.rs` para otimizar arquivos `.png` diretamente a partir dos bytes originais, preservando o fallback byte a byte da V1 e sem alterar a GUI.

### Implementation Order
1. **Task 7:** Adicionar `oxipng` (sem features extras desnecessárias, com `libdeflater` padrão) em `Cargo.toml` e substituir o caminho PNG em `src/compression.rs`.
2. **Task 8:** Adicionar testes de integração em `tests/compression.rs` validando equivalência pixel a pixel, redução real em PNG não otimizado, fallback em PNG já otimizado e erro isolado em PNG corrompido.

### Risks and Mitigations
- **Compilação de `libdeflater` (C) no MSVC:** validar no primeiro `cargo test`; se falhar, usar backend `flate2` puro Rust do próprio `oxipng`.
- **Memória em PNGs grandes:** `optimize_from_memory` opera no buffer do arquivo comprimido (sem expandir para `DynamicImage` no `image`), mantendo uso de RAM menor que o fluxo anterior.

---

## Delta Plan: `png-lossy`

Source spec: `spec/SPEC-png-lossy.md`

### Overview
Integrar `quantizr` (MIT) + `oxipng::RawImage` em `src/compression.rs` para quantizar PNGs quando `quality < 100` (com `dithering_level = 0.5`), mantendo `quality == 100` como sem perdas e preservando o fallback byte a byte.

### Implementation Order
1. **Task 9:** Adicionar `quantizr` em `Cargo.toml` e implementar o caminho `png-lossy` (`quality < 100`) em `src/compression.rs` usando `quantizr` + `oxipng::RawImage::create_optimized_png`.
2. **Task 10:** Atualizar o teste lossless em `tests/compression.rs` para `quality = 100` e adicionar testes de integração cobrindo redução em PNG truecolor (> 256 cores), preservação de transparência (`tRNS`) e fallback quando o resultado não reduz.

### Risks and Mitigations
- **Transparência em paleta indexada:** `oxipng::ColorType::Indexed { palette: Vec<RGBA8> }` aceita entradas RGBA e gera `PLTE` + `tRNS` automaticamente; validar em teste com pixels transparentes e semitransparentes.
- **Saída maior que a entrada em PNGs pequenos:** fallback byte a byte continua garantindo `output_bytes <= input_bytes`.

---

## Delta Plan: `quality-control`

Source spec: `spec/SPEC-quality-control.md`

### Overview
Adicionar `dssim` (Rust puro) e implementar `perceptual_dssim` + `search_by_dssim` em `src/compression.rs`, prontos e testados para uso pelos módulos `jpeg-webp-opt` e `ui-profiles`.

### Implementation Order
1. **Task 11:** Adicionar `dssim` em `Cargo.toml` e implementar `perceptual_dssim` (com proxy 1/2 para > 1 MP) e `search_by_dssim` (busca binária, máx. 6 iterações) em `src/compression.rs`.
2. **Task 12:** Adicionar testes validando `dssim` em imagens idênticas vs. degradadas e `search_by_dssim` encontrando o menor candidato dentro da meta (ou `None` quando nenhum atende).

### Risks and Mitigations
- **Custo de memória/CPU em imagens grandes:** proxy 1/2 acima de 1 MP e limite de 6 iterações mantêm o custo previsível.

---

## Delta Plan: `jpeg-webp-opt`

Source spec: `spec/SPEC-jpeg-webp-opt.md`

### Overview
Substituir o encoder JPEG do `image` por `mozjpeg` e `webp-lossy` por `webp` (`libwebp`) em `src/compression.rs`, codificando em memória (`Vec<u8>`) antes de comparar e gravar no disco.

### Implementation Order
1. **Task 13:** Adicionar `mozjpeg` e `webp` (removendo `webp-lossy`) em `Cargo.toml` e atualizar `src/compression.rs` para codificar JPEG/WebP em memória e gravar o menor entre candidato e original.
2. **Task 14:** Atualizar `tests/codec_support.rs` e `tests/compression.rs` (removendo uso de `webp-lossy`) e validar round-trip, fallback e build release.

### Risks and Mitigations
- **Build C no MSVC (`mozjpeg-sys` / `libwebp-sys`):** testar a compilação logo na Task 13; se algum crate exigir NASM/CMake ausente no ambiente, reportar imediatamente antes de qualquer workaround.

---

## Delta Plan: `ui-profiles`

Source spec: `spec/SPEC-ui-profiles.md`

### Overview
Adicionar `CompressionProfile` (`Fast`, `Balanced`, `Max`) em `src/compression.rs` conectando `search_by_dssim` no perfil `Max`, e atualizar `src/app.rs` com seletor de perfil, progresso incremental por arquivo e cancelamento cooperativo (`AtomicBool`) marcando itens restantes como `"Cancelado"`.

### Implementation Order
1. **Task 15:** Implementar `CompressionProfile` e `compress_file_with_profile` em `src/compression.rs` (mantendo `compress_file` como wrapper para `Balanced`), mais teste de integração para `Max`.
2. **Task 16:** Atualizar `src/app.rs` com seletor de perfil, canal de mensagens por arquivo (`ItemDone` / `Cancelled` / `Finished`), botão `"Cancelar"` com `AtomicBool` e testes unitários de atualização e cancelamento.

### Risks and Mitigations
- **Canal desconectado ou cancelamento em corrida:** ao receber `Finished` ou desconexão, qualquer item ainda em `Processing` recebe estado explícito (`Cancelled` se cancelado, `Failed` se erro inesperado) e `self.busy` volta para `false`.

---

## Delta Plan: `settings-preferences`

Source spec: `spec/SPEC-settings-preferences.md`

### Overview
Criar `src/settings.rs` para persistir idioma, tema e tamanho de fonte (`11..=22 px`) em `settings.ini` sem novas dependências; encapsular paleta (`ThemePalette`) e escala tipográfica (`TypeScale`) para suportar tema Escuro/Claro e fonte configurável em toda a UI; adicionar modal centralizado de Configurações em `src/app.rs` (movendo a troca de idioma para dentro dele).

### Implementation Order
1. **Task 17:** Criar `src/settings.rs` (`AppSettings`, `ThemeMode`, `TypeScale`, parse/serialize/load/save + testes unitários) e carregar preferências na inicialização em `src/main.rs` (título da janela já no idioma salvo).
2. **Task 18:** Adicionar strings de Configurações em `src/i18n.rs`, introduzir `ThemePalette` (Dark + Light) e `TypeScale` em `src/app.rs`, substituir tamanhos hardcoded e cores fixas, mover `PT | EN` para o modal centralizado de Configurações (`Ctrl+,` / `Esc`) e salvar ao alterar.

### Risks and Mitigations
- **Overflow de texto com fonte grande (`20–22 px`):** ajustar alturas de linha proporcionalmente à fonte (`row_h = (type_scale.body + type_scale.caption + 14.0).max(38.0)`) para evitar corte vertical em `22 px`.
