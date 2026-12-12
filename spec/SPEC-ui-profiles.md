# Spec Delta: Perfis, Progresso e Cancelamento na GUI (`ui-profiles`)

Status: implemented
Module id: `ui-profiles` (ver `spec/capability-map.md`)
Base spec: `SPEC.md` (depende de `png-lossless`, `png-lossy`, `quality-control` e `jpeg-webp-opt`)

## Objective

Expor na interface `egui` perfis de otimização (`Rápido`, `Equilibrado`, `Máximo`), progresso incremental por arquivo e cancelamento cooperativo de lote, conectando os recursos já prontos no motor (`oxipng`, `quantizr`, `dssim-core`, `mozjpeg`, `libwebp`).

## Current Behavior

Em `src/app.rs`:
- A UI oferece apenas o slider de qualidade (`1..=100`).
- O worker chama `compress_batch` e só devolve os resultados quando o lote inteiro termina.
- Não há botão para cancelar um lote em andamento.

## New Behavior

- **Perfis (`CompressionProfile` em `src/compression.rs`):**
  - `Fast` (Rápido): `oxipng::Options::from_preset(1)`, codificação direta com `quality`.
  - `Balanced` (Equilibrado — padrão): `oxipng::Options::default()` (preset 2), codificação direta com `quality`.
  - `Max` (Máximo): `oxipng::Options::from_preset(4)` e, quando `quality < 100`, usa `search_by_dssim` (`max_dssim = 0.008`) para escolher o menor candidato dentro da meta perceptual (com fallback seguro ao original).
- **Cancelamento cooperativo (`AtomicBool`):**
  - Botão `"Cancelar"` habilitado enquanto o lote está em andamento.
  - O worker verifica a flag antes de iniciar cada arquivo; itens já concluídos mantêm seu resultado e os restantes ficam marcados como `"Cancelado"`.
- **Progresso por arquivo:**
  - O worker envia cada arquivo concluído/falhado pelo canal assim que termina e chama `ctx.request_repaint()`, atualizando a lista em tempo real.
- Manter compatibilidade da API pública existente (`compress_file` / `compress_batch` usando `CompressionProfile::Balanced` por padrão) ou adicionar `compress_file_with_profile`.

## Success Criteria

- [ ] A UI permite escolher o perfil (`Rápido`, `Equilibrado`, `Máximo`) antes de iniciar a compressão.
- [ ] Durante o processamento, os itens atualizam individualmente conforme terminam e o botão `"Cancelar"` interrompe os itens restantes sem perder os já concluídos.
- [ ] `CompressionProfile::Max` aciona `search_by_dssim` quando `quality < 100` e nunca produz saída maior que a entrada.
- [ ] `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` e `cargo build --release` passam.

## Boundaries

Herda `SPEC.md`, com os seguintes deltas:
- **Always:** manter `compress_file` funcionando com comportamento padrão (`Balanced`); nunca bloquear a thread da UI; manter fallback byte a byte.
- **Ask first:** adicionar pré-visualização de imagem na janela ou habilitar Zopfli (`ultra`).
- **Never:** gravar saída maior que a entrada; sobrescrever originais.

## Out of Scope (Deferred)

- Perfil `ultra` com Zopfli (10–100× mais lento; pode entrar depois se houver demanda).
- Pré-visualização visual lado a lado na GUI (requer texturas/zoom dedicados).

## Open Questions

- Resolvidas: apenas os 3 perfis (`Rápido`, `Equilibrado`, `Máximo`) e itens não processados ao cancelar ficam marcados como `"Cancelado"`.
