# Spec Delta: PNG Com Perdas (`png-lossy`)

Status: implemented
Module id: `png-lossy` (ver `spec/capability-map.md`)
Base spec: `SPEC.md` (depende de `spec/SPEC-png-lossless.md`)

## Objective

Adicionar suporte opcional a compressão PNG com perdas (quantização para paleta indexada de até 256 cores + dithering) usando bibliotecas Rust existentes (`quantizr` MIT + `oxipng`), permitindo reduções de ~50–80% em PNGs truecolor/UI quando o usuário optar pelo modo com perdas, sem quebrar o modo sem perdas atual.

## Current Behavior

Em `src/compression.rs`, arquivos `.png` passam apenas por otimização sem perdas via `oxipng::optimize_from_memory` (conforme `spec/SPEC-png-lossless.md`). O parâmetro `quality` (1–100) é ignorado para PNG.

## New Behavior

- Quando `quality == 100`: manter o comportamento sem perdas (`oxipng::optimize_from_memory`).
- Quando `1..=99`: aplicar compressão PNG com perdas:
  1. Decodificar o PNG para RGBA8 (`image::load_from_memory`).
  2. Quantizar para paleta de até `max_colors` (até 256, proporcional a `quality`) com `quantizr` (MIT) e remapear com `dithering_level = 0.5`.
  3. Gerar o PNG indexado (`PLTE` + `tRNS` quando houver transparência) e otimizar chunks/filtros/Deflate com `oxipng::RawImage::create_optimized_png`.
  4. Comparar com o tamanho do original: **nunca** gravar arquivo maior que a entrada (fallback byte a byte preservado).
- Validar `1..=100` para `quality` em PNG (atualizando o teste V1 que passava `0` para passar `100` no modo sem perdas).
- Sem alterações na GUI neste módulo (o slider de qualidade já existe na interface e passa a afetar PNG quando `< 100`).

## Success Criteria

- [ ] PNGs truecolor com > 256 cores comprimidos no modo `png-lossy` produzem saída PNG indexada válida (decodificável por `image`) e significativamente menor que o original.
- [ ] PNGs com transparência (alpha parcial ou total) preservam o canal alpha via `tRNS` sem artefatos de cor opaca.
- [ ] O modo sem perdas existente continua inalterado e passando nos testes de equivalência pixel a pixel.
- [ ] A saída nunca excede o tamanho do original (fallback byte a byte preservado).
- [ ] `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` e `cargo build --release` passam.

## Boundaries

Herda `SPEC.md` e `spec/SPEC-png-lossless.md`, com os seguintes deltas:
- **Always:** manter o modo sem perdas como padrão seguro até `ui-profiles` expor a escolha ao usuário; preservar fallback de tamanho.
- **Ask first:** adotar crate GPL (`imagequant`) ou implementar quantizador/encoder PNG próprio do zero.
- **Never:** alterar o comportamento padrão da GUI sem aprovação; gravar saída maior que a entrada.

## Out of Scope (Deferred)

- Seleção automática de `max_colors`/`dither_strength` por métrica perceptual (SSIMULACRA2/DSSIM) → módulo `quality-control`.
- Controles de modo lossy/lossless e perfis na interface `egui` → módulo `ui-profiles`.
- Suporte a APNG animado no modo com perdas (mantém fallback/sem perdas).

## Open Questions

- Resolvidas: aplicar `png-lossy` quando `quality < 100` (`quality == 100` permanece sem perdas) e usar `dithering_level = 0.5`.
