# Revisão Context7 + Ponytail — Structura v0.1.2

**Data:** 20/12/2026

Duas revisões sobre o código da v0.1.2:

1. **Context7:** cada API externa usada foi conferida com a documentação atual da biblioteca.
2. **Ponytail:** auditoria do repositório inteiro no formato do `ponytail-audit`
   ([DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail)). A ordem é
   correto, seguro, aguenta a carga, testado, rápido, enxuto. Depois vem o inventário de
   atalhos no formato do `ponytail-debt`.

Todas as correções abaixo já estão no código. Os 32 testes do núcleo passam, e o plugin foi
recarregado no programa de teste (KF5, offscreen): menu, prévia, confirmação, KIO e
configuração inválida.

## 1. Context7: APIs externas

| Biblioteca | Verificado | Resultado |
|---|---|---|
| cxx | `Result<T>` vira `rust::Error` no C++; enums e structs compartilhados; `&Vec` | Uso correto. Um *panic* em qualquer função `extern "Rust"` aborta o processo, ou seja, o Dolphin. O código fora dos testes não tem `unwrap`, `expect` nem indexação que possa entrar em pânico; os dois fatiamentos de `&str` caem sempre em fronteira ASCII. |
| Corrosion 0.6 | `corrosion_add_cxxbridge`, CMake mínimo | Exige CMake ≥ 3.22, igual ao projeto. O `cxxbridge-cmd` é instalado pelo `cargo` na versão do `Cargo.lock`, então a primeira compilação precisa de rede. |
| KIO (KF6) | `KIO::moveAs`, `FileUndoManager::recordCopyJob`, `KJobWidgets::setWindow`, tratamento automático de erro | Igual ao padrão das notas de porte do KDE Frameworks. |
| Qt 6 | `QMessageBox::setTextFormat` | Vale para `text` e `informativeText`; `detailedText` é sempre texto simples. **Corrigido:** "Ver o erro" usava `QMessageBox::warning` em `Qt::AutoText`. |
| toml 1.x | `from_str`, `to_string_pretty` | Exigem os recursos `parse`, `display` e `serde`, que já vêm ativos por padrão. |
| Rust std | `File::lock` | Corresponde a `flock(LOCK_EX)` e **bloqueia até conseguir**. **Corrigido:** passou para `try_lock` (primeiro com laço de até 5 s; depois, uma única tentativa sem espera, veja a seção 5). |

A documentação de API da KIO para `KAbstractFileItemActionPlugin` e `KOverlayIconPlugin` não
está no Context7. Para essas duas classes, vale a conferência feita no código-fonte do
Dolphin 6 (carregamento por `QPluginLoader` em `kf6/overlayicon` e por `KPluginFactory` em
`kf6/kfileitemaction`).

## 2. Auditoria Ponytail

**O que este repositório faz:** é um plugin do Dolphin (KDE Plasma 6) que organiza arquivos em
PARA + Johnny.Decimal. O núcleo em Rust calcula os movimentos e os IDs, e o C++ executa com
KIO. Os IDs ficam registrados em `<raiz>/.structura/` para nunca serem reutilizados.

**Carga considerada:** uma pessoa, um ou dois processos do Dolphin, categorias com até alguns
milhares de itens, arquivos locais.

### Tinha que corrigir

1. **A confirmação podia congelar o Dolphin** (`rust/src/ledger.rs`, `acquire`)
   - **O que é:** antes de mover, o Structura pega uma trava de arquivo para que dois
     processos não emitam o mesmo ID.
   - **Problema:** `File::lock` espera para sempre. Isso roda na thread de interface; se outro
     processo travar segurando a trava, a janela do Dolphin para de responder.
   - **Correção:** `try_lock` em laço, com limite de 5 s. **Insuficiente:** a medição de
     responsividade mostrou a interface parada por ~5 s sob contenção. Substituída por uma
     única tentativa sem espera (seção 5).
   - **Se não corrigir:** um travamento em outro processo trava o gerenciador de arquivos.

### Devia corrigir

2. **Emblemas com cache que não envelhece** (`rust/src/plan.rs`, `overlays`)
   - **O que é:** os emblemas são calculados para cada item visível. Para caminhos via link
     simbólico havia um cache de uma pasta.
   - **Problema:** o cache ignorava mudanças de configuração e pastas criadas depois. Uma
     pasta vista por um atalho antes de "Completar estrutura" continuava sem emblemas até o
     usuário abrir outra pasta. O cache servia a um recurso que ninguém pediu (emblemas por
     atalho); a proteção do A01 não depende dele.
   - **Correção:** apagado. Os emblemas usam só a comparação textual, marcada como
     `shortcut:`. −20 linhas, sem `thread_local`/`RefCell`.
   - **Se não corrigir:** emblemas errados em pastas acessadas por atalho.

3. **Diálogo de erro interpretando texto como HTML** (`src/structuraaction.cpp`, "Ver o erro")
   - **O que é:** mostra a mensagem de configuração inválida.
   - **Problema:** `QMessageBox::warning` usa `Qt::AutoText`. A mensagem inclui o valor que o
     usuário digitou (`root = "<b>…"`), que o Qt pode tratar como rich text.
   - **Correção:** `QMessageBox` com `Qt::PlainText`.
   - **Se não corrigir:** mensagem de erro desfigurada.

4. **Duas cópias da regra "outro item já usa este ID"** (`rust/src/plan.rs`, `Ids`)
   - **O que é:** `try_preserve` e `check_preserved` decidem se um item pode manter o ID.
   - **Problema:** cada uma refazia a mesma busca. Uma mudança na regra precisaria ser feita
     nas duas.
   - **Correção:** uma única `holder()`, usada pelas duas.
   - **Se não corrigir:** risco de as duas regras divergirem.

### Bom ter

5. **Wrapper que só repassava a chamada** (`src/structuraaction.cpp`, `openUrlOf`)
   - Apagado; o código usa `toQt` direto.

6. **Template com um único tipo** (`StructuraAction::runPlan`)
   - Virou uma função comum que recebe `rust::Vec<structura::PlannedMove>`.

7. **Configuração clonada a cada emblema** (`rust/src/config.rs`, `load`)
   - O cache devolve uma cópia da `Config` para cada item visível. Com cerca de 10 categorias,
     o custo é pequeno. Trocar por `Arc<Config>` só se a listagem de pastas grandes ficar
     lenta. Não alterado.

**Veredito:** saudável depois das correções 1 a 4. Faltam a homologação no Dolphin real e o
teste de integração do plugin na CI.

**Enxuto:** −18 linhas nos fontes (−47 / +29, contando os comentários `shortcut:` novos),
−0 dependências.

**Não verificado:** carregamento no Dolphin/Plasma 6 real; como o Dolphin exibe o texto do
sinal `error()` (se interpreta rich text); trava em sistemas de arquivos de rede.

## 3. Inventário de atalhos (`ponytail-debt`)

Gerado com `grep -rnE '(#|//|/[*]) ?(shortcut|ponytail):' rust/src src`.

`rust/src/plan.rs`
- `overlays`: emblemas só por caminho textual. **Limite:** navegando por um atalho para a raiz,
  não aparecem emblemas. **Revisitar:** se alguém pedir emblemas via atalho (resolver links com
  cache por pasta).

`rust/src/ledger.rs`
- `duplicates`: relê todas as categorias a cada menu aberto. **Limite:** até milhares de itens.
  **Revisitar:** se o menu ficar lento (cache pela data de modificação das pastas).
- `acquire`: `flock` é local. **Limite:** em pasta de rede (NFS/SMB) pode não excluir outra
  máquina. **Revisitar:** se a raiz passar a ficar em rede compartilhada.

`src/structuraaction.cpp`
- `actions`: só arquivos locais. **Limite:** `smb://`, `sftp://` etc. não aparecem no menu.
  **Revisitar:** se alguém precisar organizar pastas de rede (usar URLs do KIO no núcleo).
- `runPlan`: um job por item. **Limite:** Ctrl+Z desfaz um item por vez. **Revisitar:** se
  pedirem desfazer o lote inteiro (um `KIO::move` por pasta de destino).

6 atalhos, 0 sem gatilho (o sexto, da trava, foi acrescentado na seção 5).

## 4. Aplicado ao projeto

- `AGENTS.md` na raiz: regras de trabalho no estilo Ponytail, mais o que nunca pode ser
  cortado neste projeto (contrato de IDs, proteção estrutural, validação da configuração,
  tratamento de erro na ponte `cxx`).
- O formato `shortcut: <limite>, <quando revisitar>` passa a ser a convenção para atalhos
  conhecidos.

## 5. Congelamento sob contenção (corrigido)

O teste de integração mediu, com um `QTimer` de 20 ms, o maior intervalo com o laço de eventos
da interface parado. Com a trava do registro ocupada por outro processo, a correção do item 1
(laço de `try_lock` + `sleep` por até 5 s) deixava o Dolphin parado por **~5.000 ms**.

**Opções avaliadas, da menor para a maior:**

1. **Uma única tentativa, sem espera** (escolhida). A trava ocupada é recusada na hora com a
   mensagem "Outra operação do Structura está em andamento". Só a função `acquire` muda (−11
   linhas). Sem thread, timer ou dependência; a ponte C++ não muda.
2. Novas tentativas com `QTimer` no C++, sem bloquear. Exigiria mudar a ponte para distinguir
   "ocupada" de "erro" e cuidar do tempo de vida do plugin. Ninguém pediu, e a contenção real
   é rara (um commit leva milissegundos). Fica marcada como `shortcut:` para quando a
   mensagem aparecer com frequência na prática.
3. Mover a espera para uma thread. Descartada pelo `AGENTS.md`: thread por antecipação.

**Garantias preservadas:** a recusa acontece antes de ler ou gravar o registro e o histórico,
então nada é movido e nenhum ID é consumido; a exclusão entre processos e a revalidação do plano
não mudaram.

**Testes:** `a03_busy_lock_is_refused_at_once_without_consuming_ids` (Rust: recusa em menos de
100 ms, registro e histórico intactos, o mesmo plano com `11.01` aceito depois) e
`a03_busyLockRefusesWithoutMovingAnything` (integração: interface parada ~20 ms, menos que o
limite de 250 ms; depois de liberar a trava, a mesma operação recebe `11.01`). A marcação de
falha esperada foi removida. Mutação: aceitar a trava ocupada é detectado pela integração.
