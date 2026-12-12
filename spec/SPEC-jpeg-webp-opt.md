# Spec Delta: Otimização de JPEG e WebP (`jpeg-webp-opt`)

Status: implemented
Module id: `jpeg-webp-opt` (ver `spec/capability-map.md`)
Base spec: `SPEC.md` (depende de `spec/SPEC-quality-control.md`)

## Objective

Eliminar o gargalo medido na Task 6 (JPEG levando ~1,3 s por gravação sem buffer e WebP levando ~0,9 s em `webp-lossy`) e melhorar a taxa de compressão de JPEG e WebP usando bibliotecas existentes, mantendo o fallback byte a byte e baixo uso de memória.

## Current Behavior

Em `src/compression.rs`:
- **JPEG:** usa `image::codecs::jpeg::JpegEncoder` gravando direto em `File` sem `BufWriter`, sem tabelas Huffman otimizadas e sem modo progressivo.
- **WebP:** usa `webp-lossy` (Rust puro), levando ~833 ms em 1280×720.
- Ambos gravam primeiro no arquivo de destino e, se a saída não reduzir, truncam e copiam o original.

## New Behavior

- Codificar JPEG e WebP em memória (`Vec<u8>`) antes de gravar no disco:
  - Elimina syscalls pequenas no Windows (causa do gargalo de 1,3 s no JPEG).
  - Evita gravar e truncar o arquivo de saída quando o fallback é acionado.
- **JPEG:** usar `mozjpeg` (binding C com trellis quantization, tabelas Huffman otimizadas e modo progressivo).
- **WebP:** substituir `webp-lossy` por `webp` (binding C do `libwebp`, mais rápido e compacto).
- Manter intactos a validação de qualidade (`1..=100`), preservação de formato, fallback byte a byte e isolamento de erros no lote.
- Sem alterações na GUI neste módulo.

## Success Criteria

- [ ] JPEG e WebP válidos continuam sendo lidos e gravados no formato original (decodificáveis por `image`).
- [ ] Tempo de codificação JPEG em 1280×720 cai drasticamente em relação aos ~1280 ms medidos na Task 6 (meta: < 100 ms em `--release`).
- [ ] Recompressão de JPEG já comprimido em qualidade baixa continua acionando o fallback byte a byte (nunca cresce).
- [ ] `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` e `cargo build --release` passam.

## Boundaries

Herda `SPEC.md`, com os seguintes deltas:
- **Always:** manter o fallback byte a byte (`output_bytes <= input_bytes`); testar round-trip de JPEG e WebP.
- **Ask first:** alterar o comportamento de preservação de EXIF/orientação (fora deste recorte mínimo, pode entrar depois se necessário).
- **Never:** alterar a GUI neste módulo; gravar saída maior que a entrada.

## Out of Scope (Deferred)

- Busca binária perceptual automática por perfil em JPEG/WebP → será conectada em `ui-profiles` usando `search_by_dssim` já pronto.
- Rotação automática por orientação EXIF → backlog separado.

## Open Questions

- Resolvidas: usar `mozjpeg` para JPEG e `webp` (`libwebp`) para WebP.
