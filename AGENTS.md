# AGENTS.md

Instruções para agentes de IA que trabalham neste repositório.

## Regra principal: build e testes são executados pelo usuário

O agente **não deve executar comandos de build ou de testes por conta própria**. Isso inclui, sem se limitar a:

- comandos de build (ex.: `npm run build`, `make`, `cargo build`, `go build`, `mvn package`, `gradle build`, `dotnet build`, `tsc`, `vite build`);
- comandos de teste (ex.: `npm test`, `pytest`, `go test`, `cargo test`, `mvn test`, `jest`, `vitest`, `rspec`);
- linters, verificadores de tipo e checagens de CI que rodem build ou testes (ex.: `npm run lint`, `mypy`, `tsc --noEmit`), quando forem parte do fluxo de validação.

## O que fazer em vez disso

Quando for necessário validar uma mudança com build ou testes:

1. Diga claramente ao usuário qual comando ele deve executar.
2. Explique brevemente o que esse comando verifica e o que observar na saída.
3. **Pare e aguarde** o usuário informar o resultado (saída completa, erros ou confirmação de sucesso).
4. Só depois de receber o resultado, analise a saída e continue o trabalho a partir dela.

Exemplo de mensagem esperada:

> Fiz as alterações em `src/usuario.ts`. Para validar, rode `npm test -- usuario` e me envie a saída. Vou aguardar o resultado antes de continuar.

## O que o agente pode fazer sem pedir

Operações que não compilam, não executam a aplicação e não rodam a suíte de testes, como:

- ler, pesquisar e navegar pelo código;
- editar e criar arquivos;
- instalar dependências, desde que o usuário tenha pedido explicitamente, e não dispare build ou testes junto;
- executar comandos de inspeção do Git (`git status`, `git diff`, `git log`).

## Regras de comunicação

- Não afirme que um build passou ou que os testes estão verdes sem o resultado real do usuário.
- Se uma alteração parecer quebrar algo, diga isso como hipótese e peça ao usuário para confirmar com o comando adequado.
- Se o usuário pedir explicitamente que o agente rode build ou testes, esta regra pode ser suspensa apenas para aquela solicitação específica.
