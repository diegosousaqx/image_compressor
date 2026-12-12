# Spec: Compressor de Imagens em Rust — V1

## Premissas

- Aplicativo desktop local, inicialmente voltado a uso individual; imagens não são enviadas a serviços externos.
- “Somente Rust” significa aplicação e dependências de processamento/interface no ecossistema Rust, sem frontend web, scripts auxiliares ou executáveis externos.
- “Interface otimizada” significa baixo custo de execução e janela responsiva durante compressões; a escolha inicial é `egui`/`eframe`.
- V1 processa vários arquivos por operação e mantém o formato original. Conversão entre formatos não faz parte desta versão.

## Objetivo

Criar um aplicativo desktop simples para reduzir o tamanho de arquivos PNG, JPG/JPEG e WebP sem alterar os originais.

O usuário pode selecionar imagens, escolher uma pasta de destino, iniciar a compressão e conferir por arquivo o resultado, incluindo tamanho original, tamanho final e economia. A aplicação informa falhas por arquivo sem interromper os demais itens da fila.

## Tech Stack

- Rust stable.
- `egui` com `eframe` para a interface desktop.
- `image` com apenas os codecs PNG, JPEG e WebP habilitados, para leitura e codificação PNG/JPEG.
- `webp-lossy` para codificação WebP com qualidade configurável; o crate documenta implementação em Rust puro e sem dependências.
- Sem serviços remotos ou ferramentas externas de conversão.

## Comportamento V1

- Aceitar `.png`, `.jpg`, `.jpeg` e `.webp`, sem diferenciar maiúsculas de minúsculas.
- Permitir selecionar múltiplas imagens e escolher uma pasta de saída.
- Manter o formato do arquivo de entrada; não oferecer conversão de formato.
- Usar qualidade configurável de 1 a 100 para JPEG e WebP, com padrão 80. PNG permanece sem perdas e não usa esse controle.
- Salvar cada resultado com sufixo `_compressed` na pasta escolhida; nunca sobrescrever o original. Se o destino já existir, escolher um nome livre e informar o caminho salvo.
- Manter a interface responsiva durante o processamento e apresentar estado e erro para cada arquivo.
- Exibir tamanho original, saída e economia com unidades decimais legíveis (`B`, `KB`, `MB`, `GB`; 1 KB = 1.000 B), até uma casa decimal e sem zero decimal final. Usar vírgula decimal na interface em português. Se a codificação não produzir um arquivo menor, copiar o original byte a byte para a saída e informar que não houve redução; a saída nunca deve ficar maior que a entrada.
- Metadados como EXIF não têm garantia de preservação nesta versão; isso deve ser informado antes da primeira compressão.

## Commands

Comandos previstos para o projeto Rust:

```text
cargo run
cargo test
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release
```

## Project Structure

```text
src/
  main.rs          → Inicialização do aplicativo
  app.rs           → Estado e interface egui
  lib.rs           → Exposição do núcleo para testes e componentes
  compression.rs   → Validação e processamento de imagens
tests/
  compression.rs   → Testes de formatos, configurações e arquivos de saída
```

Manter a separação mínima entre interface e compressão; não criar camadas adicionais sem necessidade comprovada.

## Code Style

Seguir `rustfmt`, nomes idiomáticos Rust (`snake_case` para funções/variáveis e `PascalCase` para tipos), tipos explícitos quando melhorarem a clareza e propagação de erros com `Result`.

```rust
fn output_name(input: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let stem = input.file_stem().ok_or("Nome de arquivo inválido")?;
    let mut name = stem.to_os_string();
    name.push("_compressed");
    if let Some(extension) = input.extension() {
        name.push(".");
        name.push(extension);
    }
    Ok(std::path::PathBuf::from(name))
}
```

## Testing Strategy

- Testes unitários junto ao código para validação de extensão, qualidade e criação de nomes sem sobrescrita.
- Testes de integração em `tests/` com imagens pequenas de amostra para leitura e gravação de PNG, JPEG e WebP.
- Verificar que arquivo de entrada permanece intacto, que uma falha individual é reportada e que o restante do lote continua.
- Reproduzir uma recodificação que aumentaria JPEG e verificar fallback byte a byte; a saída não pode exceder a entrada.
- Executar `cargo test`, `cargo fmt --check` e `cargo clippy --all-targets --all-features -- -D warnings`.
- Sem meta de cobertura numérica para V1; cobrir os critérios funcionais acima.

## Boundaries

- **Always:** manter os originais; nunca gerar uma saída maior que a entrada; validar formato e qualidade; reportar erros de forma explícita; manter a UI utilizável durante processamento.
- **Ask first:** adicionar dependências fora do conjunto Rust escolhido, alterar o escopo de plataformas ou formatos, adicionar conversão de formatos ou preservar metadados.
- **Never:** enviar imagens para terceiros; sobrescrever silenciosamente originais ou arquivos de destino; ocultar falhas de compressão.

## Success Criteria

- O aplicativo inicia como desktop sem exigir runtime de navegador, Python, Node.js ou ferramentas externas de imagem.
- Arquivos PNG, JPG/JPEG e WebP válidos podem ser lidos e gravados em seu formato original.
- A compressão em lote produz um resultado por arquivo e mostra tamanho de entrada, tamanho de saída e economia em unidades legíveis.
- Imagens inválidas ou erros de gravação são identificados no resultado correspondente; itens restantes continuam sendo processados.
- A aplicação nunca altera os arquivos de entrada e não sobrescreve silenciosamente arquivos existentes no destino.
- A saída nunca é maior que a entrada; quando a recodificação não reduz o tamanho, a saída é uma cópia exata do original.
- Qualidade JPEG/WebP é configurável entre 1 e 100; PNG continua sem perdas.
- A janela continua respondendo enquanto arquivos são processados.

## Out of Scope (Deferred)

- Conversão entre formatos — V1 preserva o formato de entrada.
- Processamento recursivo de pastas e monitoramento automático — não necessários para o fluxo inicial.
- Edição de imagem, redimensionamento, presets e compressão via linha de comando — não fazem parte do núcleo pedido.
- Preservação configurável de EXIF/metadados — requer decisão específica sobre quais metadados manter.

## Open Questions

- Nenhuma bloqueante para esta proposta; premissas acima precisam ser confirmadas antes da implementação.
