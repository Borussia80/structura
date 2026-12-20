# Changelog

## Não lançado

Sem mudança de funcionalidade.

- Testes de integração (`tests/structura_integration.cpp`, QtTest): carregam os dois plugins compilados e cobrem carregamento e metadados, menu de contexto, emblemas, prévia de lote (confirmar e cancelar), movimentação pelo KIO, Ctrl+Z e regressões A01–A04. Rodam na CI em Fedora 44/KF6 (`ctest`, offscreen, com sessão D-Bus). O teste não é instalado.
- **Defeito conhecido, medido pelo teste:** com a trava do registro ocupada por outro processo, a interface do Dolphin fica parada até o teto de 5 s (medido: ~5.000 ms), porque a espera roda na thread da interface. As garantias transacionais se mantêm (recusa, nada movido, nenhum ID emitido). Registrado com `QEXPECT_FAIL` em `a03_busyLockRefusesWithoutMovingAnything`; correção pendente de autorização. Sem contenção, a confirmação fica abaixo de 250 ms.

## 0.1.2 — bloqueios da auditoria A01–A04 (20/12/2026)

Resposta detalhada: [docs/RESPOSTA_AUDITORIA_V0.1.1.md](docs/RESPOSTA_AUDITORIA_V0.1.1.md).

- **A01:** a proteção estrutural resolve links simbólicos (caminho, ancestrais e raiz) e passa a proteger as pastas que contêm a raiz e a pasta interna `.structura`.
- **A02:** registro persistente de IDs (`.structura/registro.toml`) e histórico (`historico.log`). Um ID emitido nunca é reutilizado; lacunas não são preenchidas. Com `renumber_on_move = false`, Atribuir ID não troca IDs preservados, e IDs importados são preservados se estiverem livres. O menu avisa sobre IDs duplicados.
- **A03:** as reservas em memória com expiração foram removidas. A confirmação transacional revalida o plano sob trava de arquivo entre processos imediatamente antes do KIO; um plano obsoleto é recusado sem mover nada.
- **A04:** validação semântica da raiz e dos nomes, faixas de área únicas, destino revalidado contra a configuração atual e novo estado "estrutura incompleta" com a ação **Completar estrutura**.
- Prévia de lote em texto simples, com Cancelar como botão padrão e aviso de que Ctrl+Z desfaz um item por vez.
- Revisão com Context7 (documentação atual de cxx, Corrosion, KIO, Qt 6, toml e Rust std): a trava passou a usar `try_lock` com limite de 5 s, porque `File::lock` bloqueia indefinidamente na thread de interface; a janela "Ver o erro" força texto simples (`Qt::AutoText` poderia interpretar caminhos como rich text).
- Auditoria no estilo Ponytail ([docs/REVISAO_CONTEXT7_PONYTAIL.md](docs/REVISAO_CONTEXT7_PONYTAIL.md)): o cache de emblemas para caminhos via atalho foi removido (não envelhecia com mudanças de configuração), a regra de ID já em uso ficou num lugar só, e saíram um wrapper e um template de uso único. Atalhos conhecidos estão marcados com `shortcut:`. Novo `AGENTS.md`.
- Núcleo: 32 testes (antes 21). Requer Rust 1.89 ou mais novo (`File::try_lock`).

## 0.1.1 — correções do parecer técnico (20/12/2026)

> Nota de revisão: as alterações abaixo descrevem a intenção do pacote recebido. A [auditoria técnica](docs/AUDIT_V0.1.1.md) identificou limitações remanescentes; esta versão não está homologada.

Críticos
- Pastas da estrutura (raiz, áreas, categorias) não podem mais ser movidas ou renomeadas pelo plugin.
- IDs duplicados em operações seguidas: o destino de cada job do KIO fica reservado até ele terminar.

Altos
- Categoria reconhecida pelo caminho configurado, não pelo prefixo numérico. Subpastas como `05 Desenhos` deixam de ser tratadas como categoria (antes recebiam IDs e emblemas indevidos).
- Nova opção `renumber_on_move` para preservar o ID ao transferir entre categorias (rastreabilidade).
- Configuração inválida separada de "estrutura não criada": o menu mostra o erro e o atalho para corrigir.
- Nenhuma exceção do Rust escapa mais para o laço de eventos do Qt. Antes, "Abrir espaço de trabalho" com configuração inválida encerrava o Dolphin.
- Chaves desconhecidas no `config.toml` (erros de digitação) agora são erro, em vez de ignoradas em silêncio.

Médios
- Pré-visualização `origem → destino` com confirmação para lotes de 2 ou mais itens.

Interface
- Menu reordenado por frequência de uso: Entrada, Arquivar em, Atribuir ID.
- "Editar configuração" virou "Configurar Structura…".

## 0.1.0 — MVP
