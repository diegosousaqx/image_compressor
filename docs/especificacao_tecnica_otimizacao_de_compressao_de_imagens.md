# Especificação Técnica: Otimização de Compressão de Imagens (PNG, JPEG, WebP) em Rust

**Versão:** 1.1 (rascunho) · **Linguagem alvo:** Rust (edição 2021+) · **Foco principal:** PNG

## 1. Contexto e objetivo

O motor atual já lê e grava PNG, JPEG e WebP, mas algumas conversões (principalmente PNG) não reduzem o arquivo; esta especificação define as otimizações que fecham essa lacuna dentro do motor existente, sem reescrevê-lo.

**Stack atual**

| Componente | Uso hoje | Implicação para as otimizações |
| --- | --- | --- |
| Rust stable | Linguagem do projeto | Sem `std::simd` estável: usar crates (como `wide`) ou autovetorização |
| `egui` + `eframe` | Interface desktop | O processamento deve rodar fora da thread de UI (seção 11) |
| `image` (apenas PNG, JPEG e WebP) | Leitura e gravação de PNG/JPEG | O encoder PNG do `image` grava escala de cinza, RGB e RGBA, sem paleta (`PLTE`/`tRNS`), com pouco controle de filtros e Deflate (validar na versão usada) |
| `webp-lossy` | Gravação WebP com qualidade configurável, em Rust puro | Controle principal pela qualidade; validar quais outras opções o crate expõe (seção 9) |

**Objetivos**

- Nunca gerar um arquivo maior que o original: se o resultado não for menor, manter o original.
- PNG sem perdas: reduzir cerca de 5–25% sem alterar nenhum pixel (varia com o conteúdo).
- PNG com perdas: reduzir cerca de 50–80% por quantização para paleta indexada, com qualidade controlada por métrica perceptual.
- Aplicar ao motor as técnicas de referência (smart algorithms): quantização de cores, dithering, remoção de chunks, filtragem de scanlines e Deflate avançado.
- JPEG e WebP: ajustes dentro da stack atual.

**Premissas**

- Aplicativo local e 100% offline: nenhum arquivo, métrica ou telemetria sai da máquina.
- Roda no hardware do usuário (tipicamente 4–16 núcleos e 8–16 GB de RAM) mantendo ao máximo uso baixo de RAM e processamento (enquanto não houver processo de compressão ativo).
- As otimizações entram como módulos do motor atual; a GUI continua sendo cliente dele.

**Fora de escopo:** troca de framework de GUI, reescrita da decodificação, novos formatos (AVIF, JPEG XL), edição e redimensionamento de imagem.

## 2. Visão geral do pipeline

Fluxo para PNG (os demais formatos usam variações descritas na seção 9):

1. **Decodificação** para buffer RGBA8 interno (com conversão de 16 bits e gama quando necessário).
2. **Análise**: contagem de cores únicas, presença e uso de alpha, detecção de escala de cinza, estimativa de ruído/gradientes.
3. **Seleção de modo**: se a imagem já tem ≤ 256 cores únicas, converter diretamente para paleta (sem perdas). Caso contrário, seguir o modo configurado.
4. **Quantização de cores** (seção 4) → paleta de até 256 entradas.
5. **Dithering** (seção 5) e remapeamento dos pixels para índices.
6. **Redução de profundidade de bits**: 1, 2, 4 ou 8 bits por índice conforme o tamanho da paleta.
7. **Filtragem de scanlines** (seção 7).
8. **Compressão Deflate avançada** (seção 8).
9. **Escrita de chunks essenciais** e remoção de metadados (seção 6).
10. **Verificação**: decodificar o resultado, medir qualidade, comparar tamanho; aceitar ou descartar.

## 3. Diagnóstico e integração no motor atual

### 3.1 Diagnóstico: por que o PNG não reduz

Antes de otimizar, medir. Processar o mesmo corpus com o motor atual, com `oxipng -o4` e com `pngquant` (ferramentas locais, usadas só para comparação) e registrar por arquivo: bytes antes e depois, tipo de cor e número de cores únicas. Se as ferramentas ficam bem menores, a causa está no pipeline; se ficam parecidas, a imagem já está perto do limite.

| Sintoma | Causa provável | Correção |
| --- | --- | --- |
| PNG indexado, cinza ou de 1 bit fica maior | Regravado como RGBA 8 bits | Escolher o menor tipo de cor possível (seção 6) |
| Quase nenhuma redução em qualquer imagem | Filtro e Deflate padrão do encoder | Filtros adaptativos e Deflate avançado (seções 7 e 8) |
| Capturas de tela e UI com poucas cores ficam grandes | Sem paleta indexada | Conversão direta ou quantização (seção 4) |
| Ícones com transparência ficam grandes | RGB "sujo" sob alpha = 0, sem `tRNS` | Normalização de pixels transparentes (seção 4.4) |
| Arquivo cresce após a conversão | Metadados mantidos, entrelaçamento ou 16 bits desnecessários | Chunks e profundidade de bits (seção 6) |
| Fotografias em PNG quase não reduzem | Natureza do conteúdo | Quantização com dithering ou sugerir WebP/JPEG (seções 4, 5 e 9) |

### 3.2 Pontos de integração

A mudança principal é substituir a gravação PNG do `image` por um módulo `png_writer` próprio; leitura, GUI e demais formatos permanecem.

- **Caminho A (primeiro passo):** usar o crate `png` (já dependência transitiva do `image`) diretamente, com `set_color(Indexed)`, `set_palette`, `set_trns`, `set_filter` e `set_compression`. Cobre paleta, `tRNS` e filtros básicos.
- **Caminho B (perfis `max` e `ultra`):** escrever os chunks (`IHDR`, `PLTE`, `tRNS`, `IDAT`, `IEND`) com `crc32fast`, aplicar filtros por linha próprios e comprimir com `libdeflater` ou `zopfli`. Necessário para a busca de filtros por linha e para o Deflate avançado.
- **Contrato:** `optimize_png(&RgbaImage, &Options) -> Result<Vec<u8>>`; quem chama compara com o tamanho do original e decide manter ou substituir.

**Pontos de extensão (esboço)**

```rust
pub trait Quantizer {
    fn quantize(&self, img: &RgbaImage, max_colors: u16) -> Result<Palette>;
}

pub trait Ditherer {
    fn remap(&self, img: &RgbaImage, pal: &Palette, strength: f32) -> IndexedImage;
}

pub trait FilterStrategy {
    fn filter(&self, idx: &IndexedImage, bpp: usize) -> Vec<u8>; // scanlines com byte de filtro
}

pub trait Compressor {
    fn deflate(&self, data: &[u8], level: DeflateLevel) -> Vec<u8>;
}
```

**Dependências candidatas** (validar versão e licença antes de adotar)

| Função | Crate | Observação |
| --- | --- | --- |
| Paleta e filtros básicos | `png` | Já presente via `image` |
| Quantização | `color_quant` (NeuQuant), `imagequant` | `imagequant` tem melhor qualidade, mas é GPL-3.0+ ou licença comercial |
| Deflate rápido | `libdeflater` | Binding para código C |
| Deflate máximo | `zopfli` | Rust, lento |
| CRC dos chunks | `crc32fast` | Necessário no caminho B |
| Paralelismo | `rayon` | Candidatos de filtro e lotes |
| Métrica perceptual | `ssimulacra2`, `dssim` | Controle de qualidade (seção 10) |
| Referência e backend lossless | `oxipng` | Útil para benchmark; pode servir de backend sem perdas |

Como o aplicativo é distribuído como binário aos usuários, uma versão fechada deve evitar o `imagequant` ou adquirir a licença comercial; o trait `Quantizer` permite implementar Median Cut, Octree e K-Means próprios. Se o projeto precisa continuar em Rust puro (como o `webp-lossy`), trocar `libdeflater` por `zopfli` e por `flate2` com backend em Rust (validar disponibilidade), aceitando menos velocidade.

## 4. Quantização de cores

A quantização reduz a imagem truecolor a uma paleta de até 256 cores, e é a principal fonte de ganho no modo com perdas.

### 4.1 Median Cut

- **Princípio:** agrupar os pixels em uma caixa no espaço RGB(A); repetidamente dividir a caixa com maior variação (ou maior população × alcance) no canal mais extenso, na mediana, até obter N caixas. A cor de cada caixa é a média ponderada.
- **Prós:** rápido, determinístico, boa base.
- **Contras:** pode perder cores raras mas perceptualmente importantes; trata canais de forma uniforme.
- **Uso na spec:** algoritmo **padrão rápido** (perfil `fast`).

### 4.2 Octree Quantization

- **Princípio:** inserir pixels em uma octree de profundidade 8 (um bit por canal por nível); quando o número de folhas excede N, fundir os nós folha mais profundos/menos populosos.
- **Prós:** memória e tempo previsíveis, bom para imagens com grandes áreas planas (UI, gráficos).
- **Contras:** qualidade inferior em fotografias com gradientes suaves.
- **Uso na spec:** perfil `graphics`, selecionado quando a análise detecta poucas regiões de cor dominantes.

### 4.3 K-Means / NeuQuant (algoritmos inteligentes)

- **K-Means:** inicializa a paleta (ex.: resultado do Median Cut) e itera atribuindo pixels ao centróide mais próximo e recalculando centróides. Executar em espaço perceptual (ex.: CIELAB/OKLab) com pesos por canal e por saliência. Limitar a 5–15 iterações com critério de convergência.
- **NeuQuant:** rede neural (Kohonen) de auto-organização com amostragem configurável (fator 1–30). Produz paletas suaves para fotografias, ao custo de mais tempo.
- **Uso na spec:** perfil `smart` (padrão no modo lossy): Median Cut para inicializar + refinamento K-Means em OKLab; NeuQuant como perfil alternativo `photo`.

### 4.4 Tratamento de alpha

- Quantizar em RGBA (4 dimensões) quando houver transparência parcial.
- Pixels totalmente transparentes devem colapsar para uma única entrada (RGB irrelevante, normalizado para preto) a fim de melhorar a compressão.
- **Ordenar a paleta com as entradas transparentes primeiro** para que o chunk `tRNS` contenha apenas os valores necessários (truncado após o último alpha ≠ 255).

### 4.5 Seleção automática de perfil

| Característica detectada | Perfil |
| --- | --- |
| ≤ 256 cores únicas | Conversão direta sem perdas |
| Poucas cores dominantes, bordas nítidas | `graphics` (Octree) |
| Uso geral | `smart` (Median Cut + K-Means) |
| Fotografia / gradientes extensos | `photo` (NeuQuant, dithering ativo) |

## 5. Dithering

O dithering simula cores ausentes da paleta distribuindo o erro de quantização entre pixels vizinhos, reduzindo banding.

### 5.1 Floyd-Steinberg

- Difusão de erro com pesos 7/16 (direita), 3/16 (abaixo-esquerda), 5/16 (abaixo), 1/16 (abaixo-direita).
- **Requisitos de implementação:** varredura **serpentina** (alternando direção por linha) para evitar artefatos direcionais; buffer de erro em `f32` por duas linhas (memória O(largura)); clamp do erro acumulado para evitar manchas.

### 5.2 Dithering inteligente/adaptativo

- Aplicar dithering **apenas onde ajuda**: regiões de gradiente e baixa-média variância. Em áreas planas, bordas nítidas e texto, reduzir ou zerar a difusão (evita ruído visível e melhora a compressão).
- Parâmetro `dither_strength` ∈ \[0.0, 1.0\], modulado por um mapa de variância local (janela 3×3 ou 5×5) calculado na etapa de análise.
- Suprimir a difusão de erro através de bordas fortes (detecção Sobel) e interromper propagação de erro entre pixels com alpha muito diferente.

### 5.3 Compromisso tamanho × qualidade

Dithering **aumenta a entropia** dos índices e, portanto, o tamanho final do PNG. O laço de controle (seção 10) deve avaliar candidatos com e sem dithering e escolher o menor que satisfaça a meta perceptual. Padrão: `dither_strength = 0.5` no perfil `smart`, `0.0` no perfil `graphics`.

## 6. Estrutura PNG e remoção de chunks

### 6.1 Chunks essenciais (mantidos/escritos)

| Chunk | Conteúdo |
| --- | --- |
| `IHDR` | Largura, altura, profundidade de bits (1/2/4/8 para indexado), color type = 3 |
| `PLTE` | Paleta com até 256 entradas RGB |
| `tRNS` | Alpha por entrada da paleta, apenas se houver transparência; truncado ao último valor ≠ 255 |
| `IDAT` | Índices filtrados e comprimidos (um único chunk grande ou blocos de \~64 KiB–1 MiB) |
| `IEND` | Marcador de fim de arquivo |

> A profundidade de 8 bits é o caso geral; quando a paleta tem ≤ 16, ≤ 4 ou ≤ 2 cores, empacotar índices em 4, 2 ou 1 bit por pixel reduz os dados antes do Deflate.

### 6.2 Chunks auxiliares removidos

`tEXt`, `iTXt`, `zTXt`, `eXIf`, `pHYs`, `tIME`, `bKGD`, `hIST`, `sPLT` e demais chunks não essenciais.

### 6.3 Exceções configuráveis

- **`iCCP`, `sRGB`, `gAMA`, `cHRM`:** removidos por padrão; preservados com `--keep-color-profile`. Se o perfil for preservado, a quantização deve ocorrer no espaço de cor correto.
- **APNG (`acTL`, `fcTL`, `fdAT`):** se a imagem for animada, preservar ou rejeitar com aviso; nunca descartar silenciosamente os quadros.
- **Orientação (`eXIf`):** se a orientação ≠ 1, aplicar a rotação aos pixels antes de remover o chunk.

### 6.4 Validação

- Calcular e escrever CRC-32 para cada chunk.
- Verificar o limite de tamanho de chunk (2³¹−1 bytes) e a ordem exigida (`PLTE` antes de `IDAT`, `tRNS` após `PLTE`).

## 7. Filtragem de scanlines

Cada linha recebe um byte de filtro (0–4) que transforma os bytes em diferenças mais compressíveis:

| Filtro | Nome | Predição |
| --- | --- | --- |
| 0 | None | — |
| 1 | Sub | pixel à esquerda |
| 2 | Up | pixel acima |
| 3 | Average | média de esquerda e acima |
| 4 | Paeth | preditor de Paeth (esquerda, acima, canto) |

### 7.1 Estratégias de seleção (trait `FilterStrategy`)

1. **Fixa:** um filtro para toda a imagem (rápida, útil como baseline).
2. **Heurística de soma mínima de valores absolutos (MinSum):** para cada linha, aplicar os 5 filtros, interpretar bytes como inteiros com sinal, somar valores absolutos e escolher o menor. Padrão do perfil `fast`.
3. **Entropia / bigramas:** escolher o filtro que minimiza a entropia de Shannon (ou a contagem de bigramas distintos) da linha filtrada. Perfil `balanced`.
4. **Compressão real (brute force):** comprimir a linha (ou janelas de linhas) com Deflate rápido para cada filtro e escolher o menor resultado. Perfil `max`.
5. **Genética/busca iterativa:** otimizar a sequência de filtros por linha com mutação e avaliação via Deflate; perfil `ultra`, tempo limitado por orçamento.

### 7.2 Considerações para imagens indexadas

- Para bit depth < 8 ou paletas pequenas, filtros frequentemente **pioram** o resultado; sempre incluir o filtro 0 como candidato e testar a imagem inteira com filtro 0.
- Em imagens indexadas, o ganho depende da **ordem da paleta**: reordenar a paleta (por luminância, por frequência ou por vizinhança no espaço de cor) aumenta a correlação entre índices adjacentes. Avaliar pelo menos 2–3 ordenações no perfil `max`.
- Buffers de linha anterior e atual devem ser reutilizados (zero alocações no laço interno); usar SIMD (`std::simd` ou `wide`) nos filtros Sub/Up/Average e, quando possível, Paeth.

## 8. Compressão Deflate avançada

### 8.1 Níveis e implementações

| Perfil | Implementação | Característica |
| --- | --- | --- |
| `fast` | `libdeflater` nível 6–9 | Muito rápida, boa taxa |
| `balanced` | `libdeflater` nível 12 | Máxima taxa da libdeflate |
| `max` | `zopfli` (15–50 iterações) | 3–8% menor que zlib -9, 10–100× mais lento |
| `ultra` | `zopfli` + mais iterações + múltiplos splits de bloco | Para distribuição única/estática |

### 8.2 Técnicas avançadas

- **Estratégia de blocos:** testar divisões de blocos Huffman (dinâmico/fixo/estático) e divisão ótima de blocos (como em Zopfli).
- **Parsing ótimo (optimal parsing):** programação dinâmica para escolher comprimento/distância das correspondências LZ77 que minimizam o custo em bits.
- **Iteração de estatísticas:** repetir a compressão alimentando a próxima passada com as frequências de símbolos da anterior.
- **Janela e referência:** usar janela de 32 KiB completa; testar `max_chain`, `nice_length` e `lazy matching` no modo configurável.
- **Combinação com filtros:** o par (filtro, Deflate) deve ser avaliado em conjunto — um filtro com ligeiramente mais entropia pode produzir sequências mais repetitivas e comprimir melhor. O perfil `max` realiza refinamento em duas etapas: seleção de filtros com Deflate rápido, depois compressão final com Zopfli apenas na melhor configuração.
- **Orçamento de tempo:** cada perfil aceita `--time-budget` (ms por imagem ou por MP); ao esgotar, usar a melhor solução encontrada até então.

## 9. JPEG e WebP na stack atual

### 9.1 JPEG

- O encoder JPEG do `image` é básico (tabelas padrão, poucas opções de subamostragem e sem otimização de Huffman; validar na versão usada). Candidatos: `jpeg-encoder` (Rust puro, com tabelas Huffman otimizadas, modo progressivo e subamostragem configurável) e `mozjpeg` (binding C, com trellis quantization e melhor taxa).
- Recompressão sem perdas dos coeficientes DCT exige uma biblioteca que opere nos coeficientes (como `mozjpeg`); com a stack atual, só é possível decodificar e recodificar com perdas.
- Busca binária de qualidade guiada por métrica (seção 10), com 6–8 iterações.
- Não recomprimir JPEGs de qualidade já baixa (estimada abaixo de cerca de 60).
- Remover EXIF, XMP e comentários; aplicar a orientação aos pixels antes de remover o EXIF; preservar ICC apenas se o usuário pedir.

### 9.2 WebP

- Com o `webp-lossy`, a otimização se concentra em escolher a menor qualidade que atinja a meta perceptual (busca binária) e em remover metadados (EXIF, ICC, XMP) quando o crate permitir.
- Verificar se o crate expõe controle de esforço de compressão, pré-processamento e qualidade do canal alpha; se expuser, usar o esforço máximo nos perfis `max` e `ultra`.
- Para imagens com poucas cores e bordas nítidas, comparar com o PNG indexado otimizado e ficar com o menor, respeitando o formato de saída escolhido pelo usuário.

### 9.3 Regra comum

A análise de imagem, a remoção de metadados e o laço de controle de qualidade são compartilhados com o PNG. Em todos os formatos vale o fallback: se a saída não for menor que o original, manter o original.

## 10. Controle de qualidade e métricas

### 10.1 Métricas

| Métrica | Uso |
| --- | --- |
| **SSIMULACRA2** | Métrica perceptual principal (alvo ≥ 70 para "alta qualidade", ≥ 85 para "quase imperceptível") |
| **DSSIM** | Alternativa leve |
| **PSNR** | Apenas diagnóstico |
| **Erro máximo por canal (ΔE)** | Verificação de limites no modo lossy |

### 10.2 Laço de otimização

1. Definir a meta: `--quality <0–100>` ou `--target-ssim2 <valor>`.
2. Para PNG: busca binária sobre `max_colors` (ex.: 256 → 128 → 64 …) e/ou `dither_strength`; escolher o candidato **menor que satisfaça a meta**.
3. Para JPEG/WebP: busca binária sobre `quality` (6–8 iterações).
4. Limitar candidatos por orçamento de tempo e usar **proxy**: avaliar a métrica em versão reduzida (ex.: 1/2) para imagens grandes.
5. **Fallback:** se nenhum candidato for menor que o original, manter o arquivo original e relatar `skipped`.

## 11. Integração com a GUI e perfis

A GUI (`egui`) já existe; esta seção define só o que o motor precisa oferecer a ela.

### 11.1 Perfis de otimização

| Perfil | Quantização | Dithering | Filtro | Deflate | Uso típico |
| --- | --- | --- | --- | --- | --- |
| `fast` | Median Cut | 0.0–0.3 | MinSum | libdeflate 9 | Lotes grandes |
| `balanced` | Median Cut + K-Means | adaptativo 0.5 | Entropia | libdeflate 12 | Padrão |
| `max` | K-Means / NeuQuant | adaptativo, avaliado | Brute force | Zopfli | Assets estáticos |
| `ultra` | NeuQuant + reordenação de paleta | adaptativo, avaliado | Busca iterativa | Zopfli intensivo | Distribuição única |

### 11.2 Execução, progresso e cancelamento

- Todo o processamento roda fora da thread de UI (`std::thread` ou pool do `rayon`); o resultado volta por canal e a UI chama `ctx.request_repaint()` ao receber mensagens.
- Mensagens do motor para a UI: `Progress`, `Preview`, `Done(report)` e `Error`.
- Cancelamento cooperativo com `AtomicBool`, verificado entre etapas e dentro dos laços longos (K-Means, busca de filtros, iterações do Zopfli); meta de efeito em até 1 s.
- Por padrão usar núcleos − 1 para manter a máquina responsiva; os perfis `max` e `ultra` respeitam um orçamento de tempo configurável.

### 11.3 Pré-visualização e relatório

- A prévia do modo com perdas usa a imagem reduzida (resposta abaixo de 500 ms); o resultado final é calculado em segundo plano.
- Relatório por arquivo: bytes antes e depois, economia, tipo de cor escolhido, estratégia de filtro e Deflate, métrica perceptual e motivo de fallback (`mantido o original`).

### 11.4 Segurança dos arquivos e operação offline

- Não sobrescrever o original sem confirmação; gravar de forma atômica (arquivo temporário no mesmo diretório e `rename` ao final).
- Sem dependências de rede em tempo de execução e sem telemetria; a CI verifica que o binário não inclui cliente HTTP.

## 12. Desempenho, memória e concorrência

- **Paralelismo em lote:** `rayon` com pool configurável; uma imagem por tarefa. Dentro de uma imagem, paralelizar a avaliação de candidatos (filtros, ordenações de paleta) e não a quantização.
- **Memória:** pico alvo ≤ \~6× o tamanho do bitmap RGBA em perfis padrão; imagens > 50 MP processadas em modo *streaming* por faixas quando o algoritmo permitir (filtros e dithering; a quantização exige passo global ou amostragem).
- **Amostragem:** para a construção da paleta em imagens grandes, usar amostragem uniforme (ex.: ≤ 4 MP de pixels) sem perda perceptível.
- **Sem alocações no laço interno:** buffers reutilizáveis, `Vec::with_capacity`, `unsafe` somente em kernels SIMD revisados e testados.
- **Determinismo:** mesma entrada e mesmas opções devem produzir saída idêntica (sementes fixas, ordenação estável).

## 13. Testes e validação

- **Corpus:** capturas de tela, ícones com alpha, gradientes sintéticos, imagens de 1 bit e escala de cinza, fotografias, PNGs de 16 bits e entrelaçados (Adam7).
- **Linha de base:** guardar os tamanhos do motor atual e de `oxipng -o4`/`pngquant` por arquivo; comparar a cada mudança.
- **Propriedade sem perdas:** pixels idênticos após decodificar a saída; o resultado deve abrir no `image`, no `pngcheck` e nos navegadores.
- **Regressão de tamanho:** falhar a CI se o tamanho médio do corpus regredir mais de 1%.
- **Benchmarks:** `criterion` por etapa (quantização, dithering, filtros, Deflate).
- **Fuzzing leve:** `cargo-fuzz` no parser de chunks e nos decodificadores, por exemplo 10 minutos por alvo, rodando localmente antes de cada release (sem custo além da CPU).
- **Limites de segurança:** rejeitar dimensões e uso de memória acima do limite configurável (proteção contra decompression bombs).

## 14. Riscos e mitigação

| Risco | Mitigação |
| --- | --- |
| Licença GPL do `imagequant` | Trait `Quantizer` permite trocar por implementação própria |
| Zopfli bloqueando o uso do app | Orçamento de tempo, cancelamento e execução fora da thread de UI |
| Degradação perceptual em gradientes | Meta de SSIMULACRA2, dithering adaptativo e fallback |
| Perda de perfil de cor ou orientação | Detectar `iCCP`/`sRGB`/`eXIf`, avisar e aplicar a rotação antes de remover |
| APNG corrompido | Detectar `acTL` e preservar ou rejeitar com aviso |
| Dependência em C quebrando a política de Rust puro | Escolher alternativas em Rust (`zopfli`) quando for requisito |
| Regressão no motor existente | Manter o writer antigo atrás de uma flag até o novo passar no corpus |

## 15. Plano de implementação incremental

1. **Linha de base e fallback:** benchmark contra `oxipng`/`pngquant` e regra de nunca gravar arquivo maior que o original. Elimina os casos de aumento de tamanho.
2. **Sem perdas básico:** menor tipo de cor e profundidade de bits possíveis, normalização de pixels com alpha = 0, remoção de chunks auxiliares e sem entrelaçamento.
3. **Writer PNG próprio:** caminho A (`png` com filtros adaptativos MinSum ou entropia e Deflate melhor).
4. **Quantização:** Median Cut e depois K-Means/NeuQuant, com `tRNS` e ordenação de paleta; Octree para gráficos.
5. **Dithering:** Floyd-Steinberg serpentina e versão adaptativa, com busca guiada por meta perceptual.
6. **Perfis `max` e `ultra`:** caminho B (brute force de filtros e Zopfli), com cancelamento e orçamento de tempo.
7. **JPEG e WebP:** busca de qualidade por métrica e comparação entre formatos.

A cada etapa, repetir o benchmark e registrar o ganho médio antes de seguir.

## 16. Critérios de aceitação

- Nenhuma saída maior que a entrada.
- PNG sem perdas: pixels idênticos e tamanho médio até 3% acima de `oxipng -o4` no perfil `balanced`.
- PNG com perdas: redução média de pelo menos 60% no corpus de capturas e UI, com SSIMULACRA2 de pelo menos 80.
- Todos os arquivos gerados passam no `pngcheck` e abrem em navegadores e visualizadores comuns.
- A GUI nunca fica bloqueada por mais de 50 ms e o cancelamento tem efeito em até 1 s, inclusive no perfil `ultra`.
- O aplicativo funciona sem rede e não realiza conexões de saída.
- Fuzzing leve (10 minutos por alvo) sem falhas antes de cada release.
