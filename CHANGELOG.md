# Changelog

Todas as alterações notáveis do **Guainumbit** são documentadas neste arquivo.

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o versionamento segue [Semantic Versioning (SemVer)](https://semver.org/lang/pt-BR/):

- **`MAJOR` (`X.0.0`)**: mudança incompatível (ex.: alteração no formato de `settings.ini` sem migração, mudança de licença ou quebra na API pública da biblioteca `guainumbit`).
- **`MINOR` (`0.X.0`)**: nova funcionalidade retrocompatível (ex.: novo formato de imagem, novo recurso na interface, novo perfil de compressão).
- **`PATCH` (`0.0.X`)**: correção de bug, melhoria de performance, ajuste visual ou endurecimento de segurança sem quebra de compatibilidade.

### Regras de release
1. A versão oficial em `Cargo.toml` é a fonte da verdade e deve corresponder à tag Git anotada (`git tag -a vX.Y.Z -m "Release vX.Y.Z"`).
2. Toda release exige `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` e `cargo audit` limpos.
3. Entradas do changelog são escritas junto com a mudança em `[Unreleased]` e movidas para `[X.Y.Z] - AAAA-MM-DD` ao cortar a tag.

---

## [Unreleased]

### Added
- Rastreamento local 100% offline (`src/diagnostics.rs`): panic hook (`crash.log`), log estruturado em JSONL com rotação de 1 MB (`guainumbit.log`, `batch_id` por lote e zero PII) e botão **Abrir pasta de logs** no modal de Configurações.
- Arquivo `STATUS.md` para rastreio contínuo do estado e backlog do projeto.
- Regras de versionamento SemVer e histórico de mudanças neste `CHANGELOG.md`.

### Changed
- Refinamento visual da tela principal (borda tracejada no estado vazio, hierarquia da sidebar, contraste no tema escuro, rótulos do slider de qualidade e resumo total de economia no rodapé).
- Decomposição modular de `src/app.rs` em `src/app/{mod,theme,sidebar,queue,modals}.rs`.
- Otimização de `search_by_dssim` para pré-calcular o downscale e a imagem original fora do loop de busca binária.

### Security
- Leitura limitada de arquivo com `File::take(MAX_INPUT_BYTES + 1)` eliminando janela TOCTOU em `compress_file_with_profile`.

### Removed
- Variante não utilizada `CompressionError::InputChanged`.
