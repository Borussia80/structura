# Changelog

## Não lançado

- **O projeto passa a se chamar Kedividek** (antes Structura). Mudam o texto do menu e dos avisos, os plugins (`kedividekaction`, `kedividekoverlay`), o crate (`kedividek_core`), o namespace C++, o projeto CMake, os testes e a documentação. A configuração passa para `~/.config/kedividek/config.toml`; enquanto ela não existir, o plugin continua lendo `~/.config/structura/config.toml`. A raiz padrão de instalações novas passa a ser `~/Kedividek`; uma configuração antiga sem `root` continua com `~/Structura`. Quem apagou ou perdeu a configuração e tem um espaço em `~/Structura` precisa declarar `root` (veja "Atualizar da v0.1.x" no README). A pasta interna `.structura`, com o registro e o histórico de IDs, **não muda de nome**: o contrato de IDs fica intacto. O repositório no GitHub ainda não foi renomeado.
- **Parecer Codex da renomeação (achados 01–05):** configuração antiga sem `root` mantém `~/Structura` (01); o cache da configuração considera o caminho além da data de modificação (02); README com a remoção dos plugins antigos ao atualizar (03); IID do plugin de emblemas uniformizado para `org.kde.overlayicon.kedividek` (04); erro de acesso ao verificar a configuração deixa de ser tratado como ausência, e `init_workspace` resolve o arquivo uma única vez (05). Núcleo: 45 testes (+1 opcional).
- Testes de integração (`tests/structura_integration.cpp`, QtTest): carregam os dois plugins compilados e cobrem carregamento e metadados, menu de contexto, emblemas, prévia de lote (confirmar e cancelar), movimentação pelo KIO, Ctrl+Z e regressões A01–A04. Rodam na CI em Fedora 44/KF6 (`ctest`, offscreen, com sessão D-Bus). O teste não é instalado.
- **Corrigido o congelamento da interface com a trava ocupada.** A trava do registro passa a ser tentada uma única vez (`try_lock`, sem laço de espera nem teto de 5 s). Ocupada, a operação é recusada na hora com "Outra operação do Structura está em andamento", antes de ler ou gravar o registro: nada é movido e nenhum ID é consumido. Interface parada sob contenção: de ~5.000 ms para ~20 ms (resolução da medição). Sem thread, timer ou dependência nova; a ponte C++ não mudou.
- **Parecer Codex B01–B06** ([docs/RESPOSTA_PARECER_CODEX.md](docs/RESPOSTA_PARECER_CODEX.md)):
  - **B01:** tudo dentro de `.structura` (registro, histórico, trava) é protegido, inclusive por atalho ou link.
  - **B02:** categoria ou área que seja link para fora da raiz deixa de ser destino; o confinamento físico é verificado no plano e na confirmação.
  - **B03:** um arquivo de fora com ID (importação) só mantém o ID se ele for maior que o registro; ID já emitido não volta por importação, nem em importações simultâneas.
  - **B04:** se alguma categoria não puder ser lida por inteiro, nenhum ID é emitido; nomes não UTF-8 com ID também contam.
  - **B05:** se o histórico falhar, a operação é recusada e a mensagem informa os IDs que ficaram reservados sem histórico (o contrato de não reutilizar vale).
  - **B06:** medido, sem mudança: com ~3.800 itens, abrir o menu ~3 ms, confirmar ~4 ms, emblema ~0,001 ms (`cargo test --release -- --ignored --nocapture b06`).
  - Testes: 40 do núcleo (+1 de desempenho opcional) e 22 de integração.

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
