# Resposta ao parecer do Codex (B01–B06)

**Data:** 20/12/2026 · **Commit auditado:** `3fba857` · **Objeto:** PR #1 (mantido em rascunho)

Todos os seis achados procediam. Para B01–B05, primeiro foi escrito um teste que reproduz o
defeito, e só depois veio a correção. Os sete testes de defeito falharam no `3fba857`; um
oitavo confirma que a preservação legítima continua funcionando. B01 e B02 também têm teste de
integração com o plugin carregado. Desfazendo as correções, esses testes falham. B06 foi medido
e não exigiu mudança.

Não houve nova dependência, thread nem mudança na ponte C++.

| Achado | Caso concreto (antes) | Correção | Testes |
|---|---|---|---|
| B01 Crítico | `.structura/registro.toml` caía no ramo de "categoria" de `is_structural`, não casava e podia ser arquivado | Qualquer caminho cujo primeiro componente sob a raiz seja `.structura` é protegido; os três caminhos testados (como veio, ancestrais resolvidos, totalmente resolvido) cobrem atalho para a raiz e link para dentro da pasta | `b01_everything_inside_internal_dir_is_protected`, `b01_internalFilesAreProtected` |
| B02 Crítico | Com `41 Concluídos` → link para `/fora`, a comparação textual aceitava o destino e o KIO movia para `/fora` | `category_at` usa só a localização **física** (links resolvidos, relativa à raiz física). Vale no plano e no `commit` | `b02_category_symlinked_outside_root_is_not_a_destination`, `b02_categoryLinkedOutsideIsRefused` |
| B03 Alto | (a) `11.01` emitido, item apagado, arquivo de fora `11.01 X` preservado: ID reutilizado. (b) Duas importações de `11.05` confirmadas antes de o KIO mover a primeira | "Preservar" passa a exigir que o item **já esteja** numa categoria do espaço de trabalho. Um arquivo de fora com ID é **importação**: só mantém o ID se ele for maior que o registro (e livre). No histórico aparece como `importado`. A regra vale no plano e no `commit` | `b03_burned_id_cannot_come_back_through_an_import`, `b03_two_imports_of_same_id_before_kio_finishes`, `b03_legit_preservation_inside_workspace_still_works` |
| B04 Alto | `read_dir` com erro era pulado e nomes não UTF-8 eram ignorados: um ID existente podia parecer livre | `workspace_ids` devolve erro se uma categoria existente não puder ser lida por inteiro; plano e `commit` recusam sem emitir ID. Categoria ainda não criada (estrutura incompleta) não é erro. Nomes são lidos com `to_string_lossy`, que preserva o prefixo ASCII do ID | `b04_unreadable_category_blocks_id_emission`, `b04_non_utf8_names_still_count` |
| B05 Médio | Registro gravado, falha ao anexar o histórico: ID consumido sem explicação | Ordem mantida (registro → histórico), agora justificada no código: a ordem inversa poderia deixar um ID no histórico sem estar no registro, e ele seria reemitido. Se o histórico falhar, a operação é recusada e a mensagem lista os IDs reservados sem histórico | `b05_history_failure_refuses_operation_and_keeps_id_burned` |
| B06 Médio | Leitura das categorias e `fsync` do registro são síncronos | **Medido, sem mudança.** Ver abaixo | `b06_timings_with_thousands_of_items` (opcional) |

## B06 — medição

`cargo test --release --locked -- --ignored --nocapture b06` cria 99 itens numerados por
categoria mais 3.000 itens soltos (3.792 no total) e mede o que roda na thread da interface:

| Operação | Tempo |
|---|---|
| Abrir o menu (estado + duplicatas + plano de Atribuir ID) | ~3 ms |
| Confirmar um movimento (trava + revalidação + registro com `fsync` + histórico) | ~4 ms |
| Um emblema | ~0,001 ms |

O limite de percepção usado nos testes de integração é 250 ms. Não há motivo para mudar a
arquitetura. A medição foi feita no disco do ambiente de CI/desenvolvimento; num disco
mecânico o `fsync` pode levar dezenas de milissegundos e continuar abaixo do limite. O atalho
`shortcut:` que já existia em `duplicates` (cache por data de modificação se o menu ficar
lento) segue válido.

## Não verificado

- Homologação no Dolphin/Plasma 6 real.
- B04 com permissões reais: os testes rodam como root no container, que ignora permissões; a
  falha de leitura foi simulada com uma categoria que virou arquivo (`ENOTDIR`), o mesmo
  caminho de erro.
- B06 em disco mecânico ou em pasta de rede.
