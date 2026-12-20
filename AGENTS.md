# Instruções para agentes de código

Este projeto segue o estilo do [Ponytail](https://github.com/DietrichGebert/ponytail)
(MIT, DietrichGebert): a menor mudança que resolve a tarefa por inteiro.

## Antes de escrever

Leia a tarefa e o código que ela toca. Liste tudo o que a mudança precisa alcançar:
chamadores, testes, a ponte `cxx` (`rust/src/lib.rs` ↔ `src/*.cpp`), README, CHANGELOG.

## A menor mudança completa

1. Precisa existir? Recursos, opções e flexibilidade que ninguém pediu ficam de fora,
   citados numa linha.
2. Já existe no projeto? Use do mesmo jeito que o código ao redor (ex.: `config::resolve`,
   `Ids`, `guarded`, `toRust`/`toQt`).
3. Biblioteca padrão, Qt ou KDE Frameworks? Use. Não adicione dependência por poucas linhas.
4. Apagar é melhor que adicionar. Sem abstração, wrapper, template ou opção com um só uso.
5. Comente só o porquê que o código não mostra.
6. Lógica nova não trivial deixa um teste em `rust/src/*.rs`.
7. Atalho com limite conhecido leva um comentário `shortcut: <o limite>, <quando revisitar>`.

## Nunca cortar

- O **contrato de IDs** (`rust/src/ledger.rs`): um ID emitido nunca é reutilizado; todo
  plano passa por `commit` antes do KIO.
- A **proteção das pastas estruturais** (`Config::is_structural`), inclusive com links
  simbólicos.
- A **validação da configuração** (`Config::validate`), que é a fronteira de confiança.
- O tratamento de erro na ponte: nenhuma `rust::Error` pode escapar para o laço de eventos
  do Qt, e nenhum `panic` pode acontecer em função `extern "Rust"` (o cxx aborta o Dolphin).
- A **responsividade do Dolphin**: não introduzir espera indefinida, I/O potencialmente
  lento ou espera ativa na thread da interface. Nunca reduzir as garantias transacionais
  do registro para tornar a interface mais rápida.
- Qualquer coisa que a pessoa pediu.

## Responsividade e operações de arquivo

- O limite de 5 s para `try_lock` é um teto de segurança, não uma meta de latência.
  Se a trava estiver ocupada, a interface deve permanecer responsiva e comunicar a falha
  ou permitir nova tentativa; não prolongue o timeout para mascarar contenção.
- Não adicionar threads, filas ou cache por antecipação. Se os testes mostrarem atraso
  perceptível, retire a espera da thread da interface com a solução mínima suportada por
  Qt/KF6, preservando a exclusão entre processos, a revalidação do plano e o tratamento de erros.
- Ao mudar travas, registro, prévia ou KIO, testar contenção, cancelamento, falha, operações
  concorrentes e ausência de movimentos indevidos. Medir o tempo de resposta da interface
  sob contenção; um timeout que apenas evita travamento indefinido não prova responsividade.

## Verificar

```bash
cargo test --locked --manifest-path rust/Cargo.toml
cargo clippy --manifest-path rust/Cargo.toml --all-targets
```

Integração (plugins carregados, precisa do build KF6):

```bash
cmake -B build && cmake --build build
QT_QPA_PLATFORM=offscreen dbus-run-session -- ctest --test-dir build --output-on-failure
```

Mudou menu, prévia, confirmação ou emblemas? Atualize `tests/structura_integration.cpp`.

A CI (`.github/workflows/ci.yml`) compila e instala os dois plugins em Fedora 44/KF6.
CI verde não substitui o teste de carregamento e a homologação no Dolphin real. Para alterações
no comportamento do plugin, exigir teste de integração KF6 e registrar o que não foi validado.
Termine a resposta com uma ou duas linhas: o que ficou de fora ou não foi verificado, e
qualquer risco que a pessoa precise saber.
