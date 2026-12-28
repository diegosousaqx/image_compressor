# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Pessoas usando PCs comuns e avançados que precisam reduzir o tamanho de imagens para envio (mensagens, e-mail, uploads e web) ou para economizar espaço de armazenamento.

## Product Purpose

Reduzir o tamanho de arquivos PNG, JPG/JPEG e WebP localmente em lote, de forma segura e previsível, sem alterar os arquivos originais e sem jamais produzir uma saída maior que a entrada. Sucesso significa redução real de tamanho com fidelidade visual, transparência nos resultados por arquivo (tamanho original, final e economia) e operação fluida mesmo em lotes maiores.

## Positioning

Aplicativo desktop 100% local e offline em binário nativo Rust, sem envio de imagens a terceiros e sem telemetria, combinando motores de compressão de referência (`oxipng`, `quantizr`, `mozjpeg`, `libwebp` e busca perceptual com `dssim-core`) com garantia de fallback byte a byte (a saída nunca fica maior que o original) em uma ferramenta simples para PCs comuns e avançados.

## Operating Context

- **Superfície principal:** aplicativo desktop nativo (`egui`/`eframe`, Rust) executado em PCs comuns e avançados (validado em Windows; Linux e macOS ainda não testados manualmente).
- **Fluxo típico:** selecionar ou arrastar e soltar (*drag & drop*) múltiplas imagens PNG, JPG/JPEG ou WebP, definir pasta de destino, escolher qualidade e perfil, acompanhar o progresso por arquivo e cancelar se necessário.
- **Superfície futura:** landing page web para apresentação e distribuição do aplicativo.

## Capabilities and Constraints

- **Funcionalidades confirmadas:**
  - Compressão em lote de `.png`, `.jpg`, `.jpeg` e `.webp` preservando o formato de entrada.
  - PNG sem perdas (`quality = 100`) com `oxipng` (redução de tipo de cor/bit depth, limpeza de `alpha = 0`, remoção segura de chunks preservando `sRGB`, filtros adaptativos e `libdeflater`).
  - PNG com perdas (`quality < 100`) com `quantizr` (dithering `0.5`, transparência `tRNS`) + otimização final via `oxipng`.
  - JPEG via `mozjpeg` e WebP via `libwebp`, ambos codificados em memória.
  - Perfis de otimização: *Rápido*, *Equilibrado* (padrão) e *Máximo* (com busca binária perceptual via `dssim-core`).
  - Progresso incremental por arquivo em worker fora da thread da UI, cancelamento cooperativo (itens restantes marcados como cancelados), remoção por item e limpeza de concluídos.
  - Preservação dos originais, nomes livres com sufixo `_compressed` sem sobrescrita silenciosa, aviso de metadados EXIF antes da primeira compressão e fallback byte a byte.
- **Idiomas:** suporte inicial a **Português (pt-BR)** e **Inglês (en)** (atualmente implementado apenas em pt-BR; internacionalização pendente).
- **Restrições duráveis:**
  - 100% local e offline; sem dependências de rede em tempo de execução nem telemetria.
  - Baixo consumo de memória RAM (em repouso e durante compressões, adequado a PCs comuns e avançados).
  - Projeto open source sob licença **AGPL-3.0** (compatível com `dssim-core` e bibliotecas copyleft compatíveis com AGPL-3.0).
- **Decisões em aberto / fora do escopo atual:**
  - Nome definitivo do produto (título provisório: *Compressor de Imagens*).
  - Escopo de testes e distribuição para Linux e macOS.
  - Preservação configurável de EXIF/metadados, conversão entre formatos, redimensionamento e perfil `ultra` com Zopfli (adiados).

## Brand Commitments

- **Nome:** em aberto (título provisório no repositório: *Compressor de Imagens* / `image-compressor`).
- **Idioma e voz:** Português (pt-BR) e Inglês (en); comunicação direta, objetiva e honesta sobre o resultado real de cada arquivo (incluindo "sem redução" e falhas individuais).
- **Assets existentes:** `assets/image_compressor.png` (logo/ícone principal) e `assets/image_compressor_128.png` (ícone da janela e do executável).

## Evidence on Hand

- Aplicativo desktop funcional em `src/main.rs`, `src/app.rs` e `src/compression.rs`, com 15 testes automatizados passando (`tests/compression.rs`, `tests/codec_support.rs` e testes unitários).
- Documentação e especificações em `README.md`, `SPEC.md`, `spec/capability-map.md`, `spec/SPEC-*.md` e `docs/especificacao_tecnica_otimizacao_de_compressao_de_imagens.md`.
- Assets reais em `assets/image_compressor.png` e `assets/image_compressor_128.png`.
- Medições de diagnóstico de desempenho da V1 registradas em `tasks/todo.md` (Task 6).
- **Ausências (não fabricar):** não há depoimentos, casos de uso públicos, benchmarks pós-`mozjpeg`/`libwebp`, domínio/URL oficial de download nem capturas de tela oficiais para a landing page.

## Product Principles

1. **Segurança dos arquivos acima de tudo:** nunca alterar originais, nunca sobrescrever silenciosamente arquivos existentes e nunca gravar uma saída maior que a entrada.
2. **Privacidade total por padrão:** todo processamento ocorre localmente na máquina do usuário, 100% offline e sem telemetria.
3. **Leveza de PCs comuns a avançados:** manter baixo consumo de memória RAM em repouso e durante o processamento, com compressões fora da thread da interface para que o app permaneça responsivo.
4. **Clareza por arquivo:** reportar tamanho original, final, economia real e falhas individuais sem interromper os demais arquivos da fila.
5. **Acessibilidade e alcance bilíngue:** oferecer Português e Inglês, operação fluida por teclado/atalhos e compatibilidade com leitores de tela sempre que possível.

## Accessibility & Inclusion

- Navegação por teclado e atalhos para as ações principais.
- Suporte a leitores de tela quando possível (`accesskit` já habilitado em `eframe`).
- Suporte inicial a dois idiomas: Português (pt-BR) e Inglês (en).
