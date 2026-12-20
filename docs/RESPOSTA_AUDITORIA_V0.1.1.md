# Resposta à auditoria técnica da v0.1.1

**Versão:** 0.1.2 · **Data:** 20/12/2026 · **Referência:** [AUDIT_V0.1.1.md](AUDIT_V0.1.1.md)

Os quatro bloqueios procediam e foram resolvidos. Cada critério de aceite tem um teste de
regressão com o código do bloqueio no nome (`cargo test a01`, `a02`, `a03`, `a04`). Além dos
testes do núcleo, o plugin compilado foi carregado num programa Qt (KF5, offscreen) que
exercita menu, prévia, confirmação e KIO. A homologação no Dolphin/Plasma 6 real continua
pendente.

## Situação

| Bloqueio | Situação | Testes |
|---|---|---|
| A01 — proteção contornável por alias de caminho | Resolvido | `a01_structural_folders_are_protected`, `a01_ancestor_symlink_cannot_bypass_protection`, `a01_root_configured_through_alias`, `a01_ancestors_of_root_are_protected` |
| A02 — IDs preservados podem ser reutilizados | Resolvido | `a02_preserved_id_is_never_reissued`, `a02_round_trip_keeps_id`, `a02_imported_and_duplicate_ids_are_detected`, `a02_assign_id_does_not_renumber_preserved_ids` |
| A03 — reservas sem exclusão real | Resolvido (reservas removidas) | `a03_stale_plan_is_rejected_at_commit`, `a03_failed_job_burns_the_id`, `a03_concurrent_commits_never_share_an_id`, `a03_busy_lock_times_out_instead_of_freezing` |
| A04 — configuração admite caminhos inadequados | Resolvido | `a04_rejects_dangerous_roots_and_names`, `a04_destination_must_be_a_current_category`, `a04_incomplete_structure_is_detected_and_completed` |

## A01 — Identidade física dos caminhos

- `config::resolve` resolve links simbólicos do caminho inteiro e `resolve_parent` resolve só
  os ancestrais. `Config::is_structural` testa o caminho **como veio, com os ancestrais
  resolvidos e totalmente resolvido**, contra a raiz configurada **e** a raiz física.
- Também são protegidos: qualquer pasta que **contenha** a raiz (selecionar `~` não move o
  espaço de trabalho) e a pasta interna `.structura`.
- `category_at` aceita o destino por qualquer caminho equivalente (o atalho para
  `11 Ativos` continua sendo a categoria 11).
- Os emblemas fazem primeiro a comparação textual (sem acessar o disco) e só resolvem links
  quando ela falha, com cache de uma entrada por pasta.
- Escolha conservadora: um link simbólico que aponta para uma categoria também é tratado como
  protegido, embora movê-lo só movesse o link.

## A02 — Contrato de unicidade e permanência

**Contrato:** um ID emitido pelo Structura nunca é reutilizado no espaço de trabalho. Está
documentado no README ([Contrato de IDs](../README.md#contrato-de-ids)) e em
`rust/src/ledger.rs`.

- `<raiz>/.structura/registro.toml` guarda o maior ID emitido por categoria. Um ID novo é
  maior que o registro, que o disco (todas as categorias, não só a de destino) e que o
  próprio plano. **Lacunas não são preenchidas** (a v0.1.1 reaproveitava a primeira lacuna ao
  chegar a 99; isso foi removido).
- `historico.log` registra cada ID emitido ou preservado, com data UTC, operação, nome e
  origem.
- Com `renumber_on_move = false`:
  - o ID acompanha o item também na Entrada;
  - **Atribuir ID** não renumera um item que já tem ID de outra categoria;
  - um ID importado é preservado se estiver livre e entra no registro; se já está em uso,
    a operação é recusada.
- Duplicatas já existentes (criadas fora do Structura) são detectadas e aparecem no menu como
  **IDs duplicados: 11.07 (2×)**.
- Com `renumber_on_move = true`, um item que volta à própria categoria com um ID livre mantém
  esse ID, em vez de receber um novo.

## A03 — Confirmação transacional, sem reservas

`reserve.rs` foi removido. No lugar das reservas em memória, `ledger::commit` roda
imediatamente antes de o C++ iniciar os jobs do KIO:

1. obtém **trava exclusiva** (`flock`) em `<raiz>/.structura/trava`, que vale para todos os
   processos do Structura. A espera é limitada a 5 s (`try_lock`): como a confirmação roda na
   thread de interface do Dolphin, uma trava presa recusa a operação em vez de congelar a
   janela (`a03_busy_lock_times_out_instead_of_freezing`);
2. revalida o plano inteiro: a origem existe, o destino não existe, o destino é uma categoria
   da configuração atual, nenhum outro item usa o ID, e um ID novo é maior que o registro;
3. grava o registro de forma atômica (arquivo temporário + `rename`) e o histórico, com um
   identificador de operação (`tempo-pid-contador`);
4. libera a trava.

Se algo mudou desde a prévia (outra janela, outro processo, mudança manual), **nada é
movido** e o usuário refaz a operação. Não há prazo de expiração: a exclusão vale o tempo da
confirmação, e o registro impede reutilização depois dela. Se um job falhar ou for cancelado,
o ID fica queimado.

O teste `a03_concurrent_commits_never_share_an_id` prepara oito planos que propõem o mesmo
`11.01` e os confirma em paralelo: exatamente um é aceito.

## A04 — Validação semântica e destino atual

- Raiz: absoluta ou `~/…`, sem `.`/`..`, não pode ser a pasta pessoal nem uma pasta do
  sistema (`/`, `/usr`, `/etc`, …), verificado também depois de resolver links.
- Nomes de área e categoria: não vazios, sem espaço nas pontas, sem `/`, sem ponto inicial,
  sem caracteres de controle, até 80 caracteres.
- Faixas de área únicas; categorias dentro da faixa e sem repetição (já existia).
- **Destino revalidado contra a configuração atual** em `plan_file_into` e de novo no
  `commit`: uma categoria removida da configuração depois de o menu ser montado é recusada.
- **Estrutura incompleta ≠ ausente:** o novo estado `Incomplete` mostra
  **Completar estrutura (N pasta(s) faltando)**, que cria só o que falta. Arquivar numa
  categoria sem pasta orienta a completar a estrutura.

## Melhorias não bloqueantes atendidas

- Prévia em texto simples (`Qt::PlainText`): nomes de arquivo nunca são interpretados como
  HTML.
- **Cancelar** é o botão padrão e o de Esc.
- A prévia informa que Ctrl+Z desfaz um item por vez.

## O que continua fora

- Homologação no Dolphin/Plasma 6 real (carregamento, emblemas, desfazer).
- `flock` pode não ser respeitado em alguns sistemas de arquivos de rede.
- Ferramentas externas que criam itens numerados não participam da trava; as duplicatas que
  elas causarem são detectadas e avisadas, não impedidas.
- Desfazer de lote como uma única operação.

## Verificação contra a documentação atual (Context7)

Todas as APIs externas usadas foram conferidas com a documentação atual:

| Biblioteca | Verificado | Resultado |
|---|---|---|
| cxx | `Result<T>` vira `rust::Error` no C++; enums e structs compartilhados; `&Vec` | Uso correto. **Atenção:** um *panic* em qualquer função `extern "Rust"` aborta o processo, ou seja, o Dolphin. O código fora dos testes não tem `unwrap`, `expect` nem indexação que possa entrar em pânico; os dois fatiamentos de `&str` caem sempre em fronteira ASCII. |
| Corrosion 0.6 | `corrosion_add_cxxbridge`, CMake mínimo | Exige CMake ≥ 3.22 (o projeto exige 3.22). O `cxxbridge-cmd` é instalado pelo `cargo` na versão do `Cargo.lock`, então a primeira compilação precisa de rede. |
| KIO (KF6) | `KIO::moveAs`, `FileUndoManager::recordCopyJob`, `KJobWidgets::setWindow`, tratamento automático de erro | Igual ao padrão das notas de porte do KDE Frameworks. |
| Qt 6 | `QMessageBox::setTextFormat` | Vale para `text` e `informativeText`; `detailedText` é sempre texto simples. A prévia estava correta. **Corrigido:** a janela "Ver o erro" usava `QMessageBox::warning` em `Qt::AutoText`. |
| toml 1.x | `from_str`, `to_string_pretty` | Exigem os recursos `parse`, `display` e `serde`, que já vêm ativos por padrão. |
| Rust std | `File::lock` | Corresponde a `flock(LOCK_EX)` e **bloqueia até conseguir**. **Corrigido:** passou para `try_lock` com limite de 5 s, porque a confirmação roda na thread de interface. |
