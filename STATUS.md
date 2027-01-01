# Status do Projeto — Guainumbit

**Última atualização:** 2027-01-01  
**Licença:** GNU AGPL-3.0-or-later  
**Estado geral:** Pronto para validação final e lançamento v1.0 (desktop local/offline)

## Concluído

### Motor de compressão (`src/compression.rs`)
- [x] PNG sem perdas (`oxipng`, preservação de sRGB) e com perdas (`quantizr` + `oxipng`)
- [x] JPEG otimizado (`mozjpeg`) e WebP (`webp` / `libwebp`)
- [x] Perfis de compressão: Rápido, Equilibrado e Máximo (busca binária perceptual via `dssim-core` com pré-cálculo do original)
- [x] Fallback byte a byte (saída nunca maior que a entrada) e nomes únicos com `create_new(true)` (originais preservados)

### Interface e UX (`src/app/`, `src/i18n.rs`, `src/settings.rs`)
- [x] Interface desktop responsiva em `egui`/`eframe` com ícones `egui_material_icons`
- [x] Temas Escuro e Claro, tamanho de fonte ajustável (`11–22 px`) e idioma PT-BR / EN persistidos
- [x] Drag-and-drop com filtragem, progresso incremental por lote, cancelamento cooperativo, retry e abertura da pasta de saída
- [x] Estado vazio intencional (borda tracejada, dicas rápidas, CTA principal) e resumo total de economia no rodapé
- [x] Acessibilidade (atalhos de teclado, tooltips, rótulos `WidgetInfo::labeled`)
- [x] Decomposição modular de `src/app/` (`mod.rs`, `theme.rs`, `sidebar.rs`, `queue.rs`, `modals.rs`)

### Segurança e qualidade
- [x] Limites de arquivo (100 MB com leitura limitada sem TOCTOU), dimensões (`16384×16384 px`) e alocação (512 MB)
- [x] Validação de magic bytes (`FormatMismatch`) e `is_dir()` ao abrir pasta no SO
- [x] Auditoria de dependências e atualização de `Cargo.lock`
- [x] Zero `unsafe`, `unwrap()`, `expect()` ou `panic!` em `src/`
- [x] Observabilidade local 100% offline (`src/diagnostics.rs`: `crash.log`, `guainumbit.log` em JSONL com rotação de 1 MB, `batch_id` e zero PII) + botão **Abrir pasta de logs**
- [x] Regras de versionamento SemVer e histórico documentados em `CHANGELOG.md`

## Próximos passos / Backlog

- [ ] Adicionar capturas de tela do app em `docs/screenshots/` e referenciar no `README.md`
- [ ] Miniaturas (thumbnails) assíncronas com limite de RAM na fila de imagens
- [ ] Pipeline de CI e empacotamento/releases automatizados (Windows / Linux / macOS)
- [ ] Landing page do projeto
