# Auditoria técnica — Structura v0.1.1

**Data:** 20/12/2026  
**Base:** v0.1.0 no PR #1, commit `c905bed`  
**Objeto:** pacote `structura-dolphin-v0.1.1.7z`  
**Parecer:** aprovado para revisão e CI em branch experimental; **não aprovado para merge ou uso em produção**.

## Escopo e evidência

Inspeção estática comparativa do Rust, C++/KF6, Cargo.lock, CMake, configuração e documentação. O código recebido declara 21 testes (16 na base). A CI da v0.1.0 no [run 50629362475](https://github.com/Borussia80/structura/actions/runs/50629362475) concluiu com sucesso testes Rust, compilação/link KF6 e instalação em staging. Isso não equivale à validação da v0.1.1 nem ao carregamento no Dolphin real. Não havia Cargo/KF6 localmente; os 21 testes não foram executados nesta inspeção.

## Matriz de resposta ao parecer DesignSystem

| Item | Estado estático | Evidência |
|---|---|---|
| Proteção de raiz, áreas e categorias | Parcial — bloqueio A01 | `Config::is_structural`, `reject_structural`, menu protegido; comparação lexical |
| Colisão de IDs por operações concorrentes | Parcial — bloqueios A02/A03 | `occupied_ids`, `reserve.rs`, sinal de resultado do KIO; reservas locais e expiradas |
| Categoria por caminho em vez de prefixo | Corrigido para caminhos diretos | `Config::category_at`; teste de subpasta numerada |
| Preservação de ID para rastreabilidade | Parcial — bloqueio A02 | `renumber_on_move`; prefixo preservado, sem unicidade global |
| Configuração inválida vs. não inicializada | Melhorado | `workspace_status`, estados distintos, `deny_unknown_fields`; validação semântica ainda incompleta (A04) |
| Exceções na abertura do workspace | Corrigido no fluxo revisado | `guarded` aplicado a `workspace_root`; requer teste de integração |
| Pré-visualização de lotes | Implementada, requer teste de integração | `runPlan`, diálogo de confirmação e detalhes após 12 linhas |
| Configuração gráfica | Pendente | TOML; planejada para v0.3 |
| Internacionalização | Pendente | Strings fixas em português |

## Bloqueios de aceite

### A01 — Crítico: proteção de diretórios pode ser contornada por alias de caminho

`rust/src/config.rs:186-223` e `rust/src/plan.rs:37-46, 111-117`.

A identificação estrutural usa igualdade e prefixos textuais, sem resolver o destino físico de caminhos. Um link simbólico para a raiz, usado como componente ancestral do caminho selecionado, pode apresentar a mesma categoria por outro caminho. A comparação lexical não reconhece a pasta como estrutural. Foi verificado, em um diretório descartável, que o caminho alternativo e o real apontam para o mesmo objeto físico, embora o prefixo textual difira; o comportamento KIO não foi executado.

**Aceite:** normalizar e validar caminhos reais, rejeitar aliases perigosos e impedir movimentos de pastas estruturalmente protegidas ou de seus ancestrais; verificar também destinos que resolvam fora da raiz autorizada. Testar link simbólico ancestral, raiz configurada com alias, caminhos equivalentes e destinos antigos.

### A02 — Crítico para rastreabilidade: IDs preservados podem ser reutilizados

`rust/src/jd.rs:38-62`, `rust/src/plan.rs:49-60, 121-135, 172-187`.

Com `renumber_on_move = false`, arquivar `11.01 A.pdf` em 41 Concluídos preserva seu prefixo. Ao adicionar B.pdf na categoria 11 original vazia, `used_ids` consulta apenas o diretório 11 e `next_id` pode gerar novamente `11.01`. Além disso, Atribuir ID pode renumerar um item com prefixo de outra categoria mesmo com preservação habilitada. Sufixos de nome não resolvem a duplicidade dos identificadores.

**Aceite:** declarar o contrato de unicidade e permanência, impedir reutilização de IDs preservados (registro persistente/índice global ou desativar a promessa de permanência), impedir renumeração manual inadvertida e detectar duplicatas preexistentes. Testar movimento 11→41 seguido de nova alocação em 11, retorno, IDs importados e duplicados.

### A03 — Alto: reservas não garantem exclusão durante toda a operação

`rust/src/reserve.rs:12-38`, `src/structuraaction.cpp:197-237`.

Reservas são locais ao processo, expiram após 30 minutos e só são adquiridas depois da confirmação. O plano pode ficar obsoleto enquanto o usuário confirma; outros processos podem escolher o mesmo ID, e jobs longos podem perder a reserva. A liberação identifica o destino, não a operação proprietária. O mutex protege acessos ao mapa, não a transação planificar–reservar–executar.

**Aceite:** revalidar o plano imediatamente antes do KIO; reservar de forma atômica, identificar cada operação e manter a reserva durante todo job ativo; definir política de exclusão entre processos do Structura e tratamento seguro de mutações externas. Testar cancelamento, job >30 min, duas instâncias, corrida entre prévia e execução, falha e retry.

### A04 — Alto: configuração semântica admite caminhos inadequados

`rust/src/config.rs:123-168, 171-178, 186-203`; `rust/src/plan.rs:98-102, 224-235`.

A validação não exige raiz absoluta resolvida nem restringe nomes de área/categoria a componentes simples de diretório. A raiz relativa e nomes com separadores/segmentos de navegação podem originar caminhos fora do modelo esperado. O estado de inicialização considera apenas a Entrada e o planner aceita qualquer diretório existente após mudança de configuração entre abertura do menu e acionamento.

**Aceite:** validar raiz, nomes, faixas únicas e confinamento dos destinos; distinguir estrutura ausente de estrutura incompleta; revalidar o destino contra a configuração atual no momento de executar uma ação de arquivamento.

## Melhorias não bloqueantes para o MVP

- Na prévia, usar texto simples para nomes de arquivos e preferir ação padrão Cancelar. Testar nomes longos, caracteres de marcação, lotes mistos e falhas parciais.
- Confirmar o comportamento em `auto_id = false` e `renumber_on_move = false`, incluindo emblemas. Explicitar que Ctrl+Z atua por movimento.
- Internacionalização e configuração gráfica permanecem no roadmap.

## Próximo gate de homologação

1. Executar CI da v0.1.1: todos os 21 testes, link e instalação KF6.
2. Corrigir A01–A04 com testes de regressão; documentar contrato de IDs.
3. Testar com dados descartáveis em Dolphin/Plasma 6 no Fedora, incluindo carregamento, confirmação/cancelamento, erros, emblemas e desfazer.
4. Proteger a main e somente então liberar revisão para merge.

Nenhuma correção de código foi implementada pelo auditor nesta importação; o README ilustrado foi preservado e atualizado com ressalvas.
