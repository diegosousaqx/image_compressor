# Spec Delta: Controle de Qualidade Perceptual (`quality-control`)

Status: implemented
Module id: `quality-control` (ver `spec/capability-map.md`)
Base spec: `SPEC.md` (depende de `spec/SPEC-png-lossy.md`)

## Objective

Adicionar avaliação perceptual e busca binária de parâmetros usando `dssim` (Rust puro, leve), deixando o mecanismo pronto e testado para ser ativado pelos perfis em `ui-profiles` e pela otimização em `jpeg-webp-opt`, sem impactar o tempo do caminho padrão atual.

## Current Behavior

Em `src/compression.rs`, `png-lossy` mapeia `quality` (`1..=99`) linearmente para `max_colors` (`16..=256`), e JPEG/WebP passam `quality` diretamente ao encoder, sem verificar a qualidade perceptual do resultado.

## New Behavior

- Adicionar `dssim` (Rust puro, leve) ao `Cargo.toml`.
- Criar um helper mínimo de controle perceptual em `src/compression.rs`:
  1. `perceptual_dssim(original: &RgbaImage, candidate: &RgbaImage) -> Result<f64, CompressionError>` usando `dssim` (`0.0` = idênticas; menor é melhor).
  2. `search_by_dssim` — busca binária sobre um intervalo inteiro (`min..=max`, máx. 6 iterações) que avalia candidatos e retorna o menor (em bytes) com `dssim <= max_dssim`.
  3. Para imagens maiores que 1 MP, reduzir para 1/2 (proxy) antes de calcular o DSSIM, mantendo tempo e RAM baixos.
- Manter o fluxo padrão atual (`compress_file`) inalterado; o helper fica pronto e testado para ser acionado em `jpeg-webp-opt` e `ui-profiles`.
- Sem alterações na GUI neste módulo.

## Success Criteria

- [ ] Imagens idênticas produzem `dssim == 0.0` (ou `< 1e-6`) e imagens degradadas produzem `dssim > 0.0`.
- [ ] `search_by_dssim` escolhe o menor candidato que satisfaz `dssim <= max_dssim` (testado com `png-lossy`).
- [ ] Quando nenhum candidato satisfaz a meta, retorna `None` (permitindo fallback seguro ao original).
- [ ] `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` e `cargo build --release` passam.

## Boundaries

Herda `SPEC.md`, com os seguintes deltas:
- **Always:** manter o fallback de tamanho (`output_bytes <= input_bytes`); limitar o número de iterações (máx. 6) para não travar o worker.
- **Ask first:** implementar métrica perceptual própria do zero ou adicionar dependências C pesadas só para métrica.
- **Never:** alterar a GUI neste módulo; gravar saída maior que a entrada.

## Out of Scope (Deferred)

- Busca binária aplicada a JPEG/WebP → módulo `jpeg-webp-opt`.
- Exibição da métrica no relatório da GUI e perfis `fast`/`balanced`/`max`/`ultra` → módulo `ui-profiles`.

## Open Questions

- Resolvidas: usar `dssim` (mais leve) e deixar o helper pronto/testado para ser ativado pelos perfis em `ui-profiles`.
