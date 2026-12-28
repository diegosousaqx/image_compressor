# Spec Delta: Tela de Configurações e Persistência de Preferências (`settings-preferences`)

Status: implemented
Base spec: `SPEC.md` (e `PRODUCT.md`)

## Objective

Adicionar uma tela/modal de **Configurações** acessível a partir da interface principal com opções iniciais de **Tema** e **Tamanho de fonte** (padronizando a escala tipográfica de todo o programa), além de **persistir o idioma** (junto com tema e tamanho de fonte) em disco para que as preferências sejam restauradas automaticamente ao reabrir o aplicativo.

## Current Behavior

Em `src/app.rs` e `src/i18n.rs`:
- O tema é fixo em modo escuro (`BG_MAIN`, `BG_PANEL`, etc. como constantes globais).
- Os tamanhos de fonte são valores hardcoded espalhados em `RichText::new(...).size(...)` (`10.5`, `11.0`, `11.5`, `12.0`, `12.5`, `13.5`, `14.0`, `14.5`, `15.0`).
- O idioma (`Locale::PtBr` / `Locale::En`) pode ser alternado na barra lateral, mas volta sempre para `PtBr` ao reiniciar o aplicativo.

## New Behavior

### 1. Persistência de Preferências (`src/settings.rs`)
- Salvar e carregar um arquivo leve `settings.ini` (formato simples `chave=valor`, **sem novas dependências**) no diretório de configuração do usuário:
  - Windows: `%APPDATA%\image-compressor\settings.ini`
  - macOS: `~/Library/Application Support/image-compressor/settings.ini`
  - Linux: `$XDG_CONFIG_HOME/image-compressor/settings.ini` (fallback `~/.config/image-compressor/settings.ini`)
- Campos persistidos:
  - `locale`: `pt-BR` | `en` (padrão: `pt-BR`)
  - `theme`: `dark` | `light` (padrão: `dark`)
  - `font_size`: inteiro em `11..=22` (padrão: `14` px)
- Falhas de leitura/gravação (ex.: arquivo ausente, corrompido ou sem permissão) nunca travam o aplicativo: faz fallback silencioso para os padrões.
- Ao alterar idioma, tema ou tamanho de fonte, salvar imediatamente em disco.

### 2. Escala Tipográfica Padronizada (`TypeScale`)
- Substituir tamanhos hardcoded espalhados em `src/app.rs` por 4 papéis tipográficos semânticos derivados do tamanho base escolhido pelo usuário (`font_size: u8` em `11..=22`, padrão `14` px):
  - `title`: `base + 2.0` (título principal do app e cabeçalhos de seção como *Fila* / *Configurações*)
  - `body`: `base` (nomes de arquivos, botões principais, labels de controle)
  - `label`: `(base - 1.5).max(10.0)` (labels secundários, botões secundários, valores de tamanho/economia)
  - `caption`: `(base - 2.5).max(9.5)` (dicas inline, subtítulos/caminhos, badges, cabeçalhos de tabela)
- Todos os textos da interface (barra lateral, fila, modais e tela de configurações) passam a usar esses 4 papéis.

### 3. Paleta de Tema (`ThemeMode` + `ThemePalette`)
- Encapsular todas as cores de UI em `ThemePalette::from(ThemeMode)`:
  - `ThemeMode::Dark` (padrão): mantém exatamente a paleta dark atual (`#04060b`, `#070a12`, `#17367a`, `#d6dff5`, `#4edea3`, etc.).
  - `ThemeMode::Light`: paleta clara de alto contraste (≥ 4,5:1 em textos), com superfícies neutras (`#f5f7fb`, `#ffffff`, `#eef2f8`), bordas suaves (`#d5dce8`), destaque azul (`#1d4ed8` / `#eff6ff`) e verde/vermelho/âmbar ajustados para fundo claro.
- Aplicar `Visuals::dark()` ou `Visuals::light()` dinamicamente sempre que o tema mudar.

### 4. Tela de Configurações na UI (Modal Centralizado)
- Remover o seletor rápido `PT | EN` do topo da barra lateral e colocar um botão discreto de **Configurações** (`Configurações` / `Settings`, atalho `Ctrl+,`).
- Abre um **modal centralizado** (`egui::Window`, com fundo escurecido como o aviso EXIF) contendo:
  - **Idioma:** Português (Brasil) / English
  - **Tema:** Escuro / Claro
  - **Tamanho da fonte:** controle contínuo/numérico em `px` (`11..=22 px`, padrão `14 px`, ex.: `17 px`) com aplicação imediata (live preview) e botão para restaurar `14 px`.
- Fechável via botão `"Fechar"` / `"Close"`, clique fora do modal ou tecla `Esc`.

## Success Criteria

- [ ] Alterar idioma, tema ou tamanho de fonte atualiza a interface imediatamente e persiste em `settings.ini`; ao reabrir o app, as preferências escolhidas são restauradas (inclusive o título da janela no idioma salvo).
- [ ] Todos os textos de `src/app.rs` usam os 4 papéis tipográficos (`title`, `body`, `label`, `caption`) escalados por `FontScale`, sem valores de fonte soltos.
- [ ] Tanto o tema Escuro quanto o tema Claro mantêm legibilidade e contraste adequados em todos os estados (fila vazia, itens pendentes, concluídos, falhas, modal EXIF e tela de configurações).
- [ ] Arquivo `settings.ini` ausente ou inválido faz fallback seguro para os padrões (`PtBr`, `Dark`, `Medium`) sem erro.
- [ ] Testes unitários cobrem serialização/desserialização de `AppSettings`, fallback em conteúdo inválido e cálculo da escala tipográfica.
- [ ] `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` e `cargo build --release` passam (validados pelo usuário conforme `AGENTS.md`).

## Boundaries

Herda `SPEC.md` e `PRODUCT.md`, com os seguintes deltas:
- **Always:** manter 100% offline/local; zero novas dependências no `Cargo.toml`; manter a janela responsiva em `760×520` mesmo com fonte `Large`.
- **Ask first:** adicionar novas dependências (ex.: `serde`/`directories`) ou persistir histórico de arquivos/pastas além das preferências pedidas.
- **Never:** travar a inicialização se o arquivo de configuração não puder ser lido ou gravado; executar build/testes sem aprovação do usuário (conforme `AGENTS.md`).

## Out of Scope (Deferred)

- Tema automático seguindo o sistema operacional (`System`) — pode ser adicionado depois sem mudar o formato de `settings.ini`.
- Persistir última pasta de destino, qualidade ou perfil padrão — fora deste escopo inicial.
- Customização livre de cores ou fontes externas.

## Open Questions

- Resolvidas: modal centralizado (`egui::Window`), troca de idioma movida para dentro de Configurações, e tamanho de fonte numérico em `px` (`11..=22 px`, padrão `14 px`).
