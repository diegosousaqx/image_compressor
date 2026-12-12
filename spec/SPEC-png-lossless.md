# Spec Delta: PNG Sem Perdas (`png-lossless`)

Status: implemented
Module id: `png-lossless` (ver `spec/capability-map.md`)
Base spec: `SPEC.md`

## Objective

Substituir a regravação PNG atual (que usa o encoder padrão do crate `image` e frequentemente gera arquivos maiores ou sem redução) pelo otimizador sem perdas `oxipng`, reduzindo o tamanho de arquivos PNG sem alterar nenhum pixel.

## Current Behavior

Em `src/compression.rs` (conforme `SPEC.md`), arquivos `.png` são decodificados via `image::open` e regravados com `image.write_to(output, ImageFormat::Png)`. Nos testes da Task 6, esse fluxo produziu 0% de redução (acionando o fallback de cópia do original) porque não reduz tipo de cor, profundidade de bits, chunks auxiliares, filtros adaptativos nem Deflate avançado.

## New Behavior

- Para arquivos `.png`, ler os bytes originais e otimizá-los em memória com `oxipng::optimize_from_memory` (sem decodificar/reencodar via `image`).
- Usar configuração padrão equilibrada:
  - `Options::default()` do `oxipng` (preset padrão) com `optimize_alpha = true` (limpeza de RGB sob `alpha = 0`), `strip = StripChunks::Safe` (preserva perfil de cor `sRGB` e chunks críticos de cor) e `interlace = Some(Interlacing::None)`.
- Manter intacta a regra de fallback da V1: se o resultado otimizado for maior ou igual ao arquivo original, copiar o original byte a byte e reportar "sem redução".
- Em caso de PNG inválido/corrompido, retornar `CompressionError` explícito sem interromper os demais arquivos do lote.
- Sem alterações na interface `egui` neste módulo.

## Success Criteria

- [ ] PNGs válidos continuam abrindo normalmente após otimização e possuem **pixels idênticos** ao original quando decodificados (sem perdas).
- [ ] Um PNG RGBA/UI com poucas cores ou metadados auxiliares tem redução real de tamanho (não cai no fallback).
- [ ] Um PNG já otimizado nunca gera saída maior que a entrada (fallback byte a byte preservado).
- [ ] PNG inválido/corrompido falha apenas no item correspondente sem interromper o lote.
- [ ] `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` e `cargo build --release` passam.

## Boundaries

Herda todas as regras de `SPEC.md`, com os seguintes deltas:
- **Always:** validar equivalência pixel a pixel nos testes de integração; manter o fallback de tamanho.
- **Ask first:** habilitar backend Zopfli por padrão (custo alto de CPU) ou remover perfis de cor (`iCCP`/`sRGB`) sem opção na UI.
- **Never:** alterar pixels no modo sem perdas; adicionar cliente HTTP/rede ou telemetria.

## Out of Scope (Deferred)

- Quantização com perdas e dithering → módulo `png-lossy`.
- Perfis selecionáveis na UI (`fast`/`balanced`/`max`/`ultra`), Zopfli e cancelamento cooperativo → módulo `ui-profiles`.
- Opção de preservar/remover perfil de cor na interface → `ui-profiles`.

## Open Questions

- Resolvidas: preset padrão do `oxipng` (`Options::default()`) e preservação de perfil de cor `sRGB` (`StripChunks::Safe`).
