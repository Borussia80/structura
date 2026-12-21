<h1 align="center">
  <img src="docs/assets/readme/banner.svg" alt="Kedividek · Organização nativa de arquivos no KDE Dolphin" width="1000">
</h1>

<p align="center"><strong>Organize seus arquivos com PARA e Johnny.Decimal, diretamente no Dolphin</strong></p>

<p align="center">
  <a href="#sobre-o-kedividek"><img alt="MVP v0.1.2 experimental" src="https://img.shields.io/badge/MVP-v0.1.2-176b94?style=flat-square"></a>
  <a href="rust/Cargo.toml"><img alt="Núcleo em Rust" src="https://img.shields.io/badge/n%C3%BAcleo-Rust-b7410e?style=flat-square"></a>
  <a href="CMakeLists.txt"><img alt="Integração KDE Frameworks 6" src="https://img.shields.io/badge/integra%C3%A7%C3%A3o-KF6-3daee9?style=flat-square"></a>
  <a href="https://github.com/Borussia80/structura/actions/workflows/ci.yml"><img alt="CI Fedora 44 / KF6" src="https://github.com/Borussia80/structura/actions/workflows/ci.yml/badge.svg?branch=feat%2Frename-kedividek"></a>
  <a href="LICENSE"><img alt="GPL-3.0-or-later" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0--or--later-52616e?style=flat-square"></a>
</p>

<p align="center">
  <a href="#executar">Instalação</a> ·
  <a href="#exemplos">Exemplos</a> ·
  <a href="#documentação">Documentação</a>
</p>

## Sobre o Kedividek

Plugin nativo do **KDE Dolphin** para organizar arquivos e pastas no sistema de arquivos local, combinando uma estrutura **PARA** (Projetos, Áreas, Recursos e Arquivo) com a numeração **Johnny.Decimal**. A Entrada funciona como caixa de triagem; o núcleo em Rust planeja os destinos e os IDs, enquanto a integração C++/KF6 executa as operações via KIO.

O objetivo é reduzir o esforço de arquivamento sem substituir o gerenciador de arquivos. Os documentos permanecem acessíveis pelo Dolphin e por qualquer outra ferramenta do sistema de arquivos.

*Native KDE Dolphin plugin for file organization using PARA and Johnny.Decimal, built with Rust, C++ and KDE Frameworks 6.*

> **Situação: MVP v0.1.2 experimental, em revisão.** A v0.1.2 resolve os bloqueios A01–A04 da [auditoria técnica](docs/AUDIT_V0.1.1.md) — veja a [resposta à auditoria](docs/RESPOSTA_AUDITORIA_V0.1.1.md). A CI compila e testa os plugins em Fedora 44/KF6. Falta a homologação no Dolphin/Plasma 6 real; consulte [Validação](#validação) antes de usar o plugin com dados reais.

## Conteúdo

- [Recursos](#recursos)
- [Estrutura de organização](#estrutura-de-organização)
- [Exemplos](#exemplos)
- [Executar](#executar)
- [Fluxo de trabalho](#fluxo-de-trabalho)
- [Estrutura](#estrutura)
- [Validação](#validação)
- [Roadmap](#roadmap)
- [Documentação](#documentação)
- [Aviso e licença](#aviso-e-licença)

## Recursos

### Menu de contexto

| Ação | Comportamento no MVP |
|---|---|
| Criar estrutura PARA + Johnny.Decimal | Cria a árvore inicial em `~/Kedividek` (ou raiz configurada) e o arquivo de configuração, quando ausente |
| Completar estrutura | Aparece quando faltam pastas de categoria (configuração ampliada ou pastas apagadas) e cria só as que faltam |
| Arquivar em → área → categoria | Planeja a movimentação e, com `auto_id = true`, atribui ID na categoria de destino |
| Mover para a Entrada | Move para a categoria de triagem e, por padrão, remove o prefixo de ID reconhecido |
| Atribuir ID Johnny.Decimal | Numera os itens elegíveis no lugar; não renumera os que já têm ID da categoria, nem IDs preservados quando `renumber_on_move = false` |
| Abrir espaço de trabalho | Abre a raiz configurada |
| Configurar Kedividek… | Abre o TOML no aplicativo associado |

O KIO é responsável pelas operações de arquivo, progresso, erro e registro para desfazer. Em operações com vários itens, o desfazer funciona por movimento; a operação em lote não é atômica.

Lotes com dois ou mais movimentos mostram uma prévia em texto simples, com **Cancelar** como botão padrão. Antes de executar, o plano é revalidado (veja [Contrato de IDs](#contrato-de-ids)); se a pasta mudou desde a prévia, nada é movido. Quando há itens diferentes com o mesmo ID, o menu exibe o aviso **IDs duplicados**.

### Emblemas

| Estado | Ícone temático |
|---|---|
| Item na Entrada, aguardando triagem | `emblem-important` |
| Item sem ID ou com prefixo incompatível (se `renumber_on_move = true`) | `emblem-warning` |
| Item com ID da categoria | Sem emblema adicional |

Os emblemas são fornecidos pelo tema de ícones do KDE.

## Estrutura de organização

**PARA** organiza os arquivos por finalidade: Projetos (trabalho em andamento), Áreas (responsabilidades contínuas), Recursos (materiais de referência) e Arquivo (itens concluídos). A Entrada reúne os itens que ainda não foram classificados.

**Johnny.Decimal** identifica áreas, categorias e itens por números. O perfil inicial combina faixas de área e categorias de dois dígitos. Um ID de item contém a categoria e o número sequencial, por exemplo `11.04 Proposta.pdf`.

```text
~/Kedividek/
├── 00-09 Sistema/
│   └── 01 Entrada/
├── 10-19 Projetos/
│   ├── 11 Ativos/
│   └── 12 Em espera/
├── 20-29 Áreas/
│   ├── 21 Trabalho/
│   └── 22 Pessoal/
├── 30-39 Recursos/
│   ├── 31 Referências/
│   └── 32 Modelos/
└── 40-49 Arquivo/
    └── 41 Concluídos/
```

Pastas protegidas: a raiz, as áreas, as categorias, a pasta interna `.structura` com tudo o que há nela e qualquer pasta que **contenha** a raiz. Uma categoria ou área que seja link simbólico para fora da raiz não é aceita como destino. A verificação resolve links simbólicos, então um atalho para a raiz não contorna a proteção. Uma pasta só é categoria se estiver no caminho configurado (`raiz/área/categoria`); subpastas numeradas, como `11.01 Brava/05 Desenhos`, são pastas comuns.

A configuração local fica em `$XDG_CONFIG_HOME/kedividek/config.toml` (por padrão, `~/.config/kedividek/config.toml`); enquanto ele não existir, o plugin usa o `structura/config.toml` da época em que o projeto se chamava Structura. A raiz, o perfil, a Entrada e a numeração automática são configuráveis; veja [config.example.toml](config.example.toml). O plugin relê a configuração quando sua data de modificação muda.

A configuração é validada antes do uso: a raiz precisa ser absoluta (ou começar com `~/`), sem `.`/`..`, e não pode ser a pasta pessoal nem uma pasta do sistema; nomes de área e categoria não podem estar vazios, conter `/`, começar com ponto ou ter caracteres de controle; cada faixa de área pode ser usada uma vez; chaves desconhecidas são erro. Uma configuração inválida aparece no menu com a mensagem de erro.

### Contrato de IDs

**Um ID emitido pelo Kedividek nunca é reutilizado no espaço de trabalho** — nem depois que o item muda de categoria, é arquivado ou apagado, nem se a operação falhar.

- `<raiz>/.structura/registro.toml` guarda o maior ID já emitido em cada categoria. Um novo ID é sempre maior que esse valor e que qualquer ID presente no disco; lacunas não são preenchidas.
- `<raiz>/.structura/historico.log` registra cada ID emitido ou preservado: data (UTC), operação, ID, nome e origem.
- Antes de cada execução, o plano é revalidado contra o disco e o registro sob **trava de arquivo exclusiva**, que vale para todos os processos do Kedividek. Se outro processo emitiu o ID, se o destino já existe ou se a origem sumiu, a operação é recusada sem mover nada. Se a trava estiver ocupada, a operação é recusada na hora, sem espera, e nenhum ID é consumido; basta tentar de novo.
- Se um movimento falhar depois da confirmação, o ID fica queimado: consta no histórico e não volta a ser emitido.
- Com `renumber_on_move = false`, o ID acompanha o item entre categorias e na Entrada. Um arquivo **de fora** do espaço de trabalho com ID (importação) só mantém o ID se ele for maior que o último emitido na categoria e ninguém mais o usar; caso contrário, a operação é recusada.
- Se alguma categoria não puder ser lida por inteiro, nenhum ID é emitido. Se o histórico não puder ser gravado, a operação é recusada e a mensagem informa os IDs que ficaram reservados.

Não edite `.structura/` à mão. A pasta mantém o nome da época em que o projeto se chamava Structura, para não mexer no registro de IDs de espaços já criados. Ferramentas externas que criem itens numerados não participam da trava; as duplicatas que elas causarem aparecem no aviso **IDs duplicados**.

## Exemplos

Um documento pode seguir da triagem até o arquivo definitivo, sem sair do Dolphin:

`01 Entrada/Proposta.pdf` → `11 Ativos/11.01 Proposta.pdf` → `41 Concluídos/41.01 Proposta.pdf`

| Operação | Origem | Resultado ilustrativo |
|---|---|---|
| Triagem | `Proposta.pdf` | `01 Entrada/Proposta.pdf` |
| Arquivamento | `Proposta.pdf` | `11 Ativos/11.01 Proposta.pdf` |
| Numerar no lugar | `11 Ativos/Relatório.pdf` | `11 Ativos/11.02 Relatório.pdf` |
| Transferência | `11.01 Proposta.pdf` | `41 Concluídos/41.01 Proposta.pdf` |
| Retorno à Entrada | `41.01 Proposta.pdf` | `01 Entrada/Proposta.pdf` |
| Conflito nominal na Entrada | `Nota.pdf` já existe | `Nota (2).pdf` |

Os números ilustram uma categoria de exemplo; a numeração real depende do [registro de IDs](#contrato-de-ids). Com `renumber_on_move = false`, a transferência mantém o prefixo (`41 Concluídos/11.01 Proposta.pdf`), e `11.01` não volta a ser emitido na categoria 11.

## Executar

### Fedora / KDE Plasma 6

Enquanto o PR inicial não estiver mesclado, clone a branch de desenvolvimento com `git clone -b feat/rename-kedividek https://github.com/Borussia80/structura.git`, ou execute o comando de troca de branch indicado abaixo.

Requisitos: Qt 6.6 ou superior, KDE Frameworks 6, CMake 3.22 ou superior, toolchain Rust/Cargo e compilador C++.

```bash
git clone https://github.com/Borussia80/structura.git
cd structura
# Enquanto o PR inicial estiver em revisão, execute também:
git switch feat/rename-kedividek

sudo dnf install git cmake make gcc-c++ extra-cmake-modules \
  qt6-qtbase-devel kf6-kio-devel kf6-kcoreaddons-devel \
  kf6-kjobwidgets-devel rust cargo

cargo test --locked --manifest-path rust/Cargo.toml
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build -j$(nproc)
sudo cmake --install build
```

A primeira compilação obtém o [Corrosion](https://github.com/corrosion-rs/corrosion) e compila as dependências Rust; é necessário acesso à rede.

Reinicie o Dolphin após a instalação e confira se **Kedividek** está habilitado em **Configurar → Menus de contexto**. Os emblemas são carregados pelo plugin de overlay.

### Atualizar da v0.1.x (Structura)

O projeto se chamava Structura, e os plugins antigos têm outro nome de arquivo. `cmake --install` não os remove, e com os dois instalados o Dolphin mostra dois menus e dois conjuntos de emblemas. Antes de usar a versão nova, apague os módulos antigos no mesmo prefixo em que foram instalados e reinicie o Dolphin por completo:

```bash
# Prefixo /usr (instalação com sudo); ajuste o caminho se usou outro prefixo
sudo rm /usr/lib64/qt6/plugins/kf6/kfileitemaction/structuraaction.so \
        /usr/lib64/qt6/plugins/kf6/overlayicon/structuraoverlay.so
kquitapp6 dolphin
```

A configuração antiga (`~/.config/structura/config.toml`) continua valendo enquanto não existir `~/.config/kedividek/config.toml`. Se ela não declara `root`, a raiz continua `~/Structura`. Se você perdeu a configuração e tem um espaço em `~/Structura`, crie `~/.config/kedividek/config.toml` com:

```toml
root = "~/Structura"
```

O registro de IDs fica em `.structura` dentro da raiz e não muda de lugar.

### Desenvolvimento sem instalar no sistema

```bash
cmake -S . -B build/local -DCMAKE_INSTALL_PREFIX="$HOME/.local"
cmake --build build/local && cmake --install build/local
QT_PLUGIN_PATH="$HOME/.local/lib64/qt6/plugins:$QT_PLUGIN_PATH" dolphin
```

O caminho de plugins pode variar conforme a distribuição e arquitetura. Feche instâncias anteriores do Dolphin antes de validar o plugin.

## Fluxo de trabalho

1. **Preparar.** Em ambiente descartável, crie a estrutura e confira a configuração.
2. **Capturar.** Use a Entrada para reunir os itens ainda não classificados.
3. **Classificar.** Selecione os arquivos e escolha a área e a categoria de destino.
4. **Planejar e numerar.** O Rust calcula o nome, o destino e eventuais ajustes por conflito, de acordo com a configuração.
5. **Executar.** A camada C++ solicita o movimento pelo KIO. Confira o resultado e as mensagens de erro.
6. **Conferir.** Use os emblemas para localizar pendências; quando necessário, numere os itens no lugar ou desfaça o movimento.

## Estrutura

```text
rust/src/config.rs        configuração TOML, validação e cache
rust/src/jd.rs            interpretação e formatação de IDs
rust/src/plan.rs          planejamento de operações e regras de emblemas
rust/src/ledger.rs        registro persistente de IDs, trava e confirmação transacional
rust/src/lib.rs           API Rust exposta por cxx
src/kedividekaction.*     menu de contexto e execução das operações via KIO
src/kedividekoverlay.*    integração dos emblemas de ícones
src/rustbridge.h          conversões entre tipos Qt e Rust
CMakeLists.txt            compilação e instalação dos dois plugins
config.example.toml       perfil de configuração personalizável
.github/workflows/ci.yml  testes Rust, build KF6 e instalação em staging
docs/assets/readme/       ilustrações vetoriais da documentação
```

O núcleo Rust é independente da interface. O C++ orquestra as operações reais; o KIO continua responsável pela execução. Essa separação permite testar regras de organização sem depender do KDE, mas não substitui testes de integração do gerenciador de arquivos.

## Validação

```bash
cargo test --locked --manifest-path rust/Cargo.toml
```

O núcleo reúne 45 testes (mais um de desempenho opcional, `b06_*`): IDs, conflitos de nomes, Entrada, troca de categoria, emblemas, validação da configuração e regressões de cada bloqueio da auditoria (`a01_*` a `a04_*` e `b01_*` a `b05_*` em `plan.rs` e `config.rs`), inclusive links simbólicos, ID preservado e não reutilizado, plano obsoleto, oito confirmações concorrentes e a compatibilidade com a configuração antiga do Structura (raiz implícita, cache por caminho e erro de acesso).

| Verificação | Estado |
|---|---|
| Núcleo Rust | 45 testes, executados na CI |
| Compilação e instalação em staging KF6 | CI em Fedora 44 ([GitHub Actions](https://github.com/Borussia80/structura/actions)) |
| Plugins KF6 carregados (integração) | 22 testes em `tests/kedividek_integration.cpp`, executados na CI com `ctest`: carregamento, menu, emblemas, prévia (confirmar e cancelar), KIO, desfazer e regressões A01–A04, B01 e B02 |
| Responsividade com a trava ocupada | Medida na integração: recusa imediata, interface parada < 250 ms (~20 ms) |
| Carregamento no Dolphin/Plasma 6 real | Pendente de homologação |
| Arquivamento em lote, conflitos e desfazer em KDE real | Pendente de homologação |

A CI não comprova, por si só, o funcionamento visual dos plugins ou a segurança de todas as operações de arquivo.

## Roadmap

| Versão | Escopo |
|---|---|
| v0.1.2 (MVP) | Estrutura PARA + Johnny.Decimal; menu, proteção com links resolvidos, registro persistente de IDs, confirmação transacional, prévia de lotes e configuração TOML validada |
| v0.2 | Homologação em Dolphin/Plasma 6, testes de integração do plugin na CI, desfazer de lote |
| v0.3 | Configuração gráfica nativa, pesquisa e destinos recentes/favoritos, assistente de configuração |
| v1.0 | Pacote RPM, internacionalização, documentação e validação de distribuição |

As versões futuras são uma proposta de evolução, não funcionalidades implementadas.

## Documentação

- [CHANGELOG.md](CHANGELOG.md) — alterações por versão
- [docs/AUDIT_V0.1.1.md](docs/AUDIT_V0.1.1.md) — parecer de auditoria e bloqueios de aceite
- [docs/RESPOSTA_AUDITORIA_V0.1.1.md](docs/RESPOSTA_AUDITORIA_V0.1.1.md) — como cada bloqueio foi resolvido e testado
- [docs/RESPOSTA_PARECER_CODEX.md](docs/RESPOSTA_PARECER_CODEX.md) — correção e testes dos achados B01–B06
- [docs/REVISAO_CONTEXT7_PONYTAIL.md](docs/REVISAO_CONTEXT7_PONYTAIL.md) — APIs conferidas com a documentação atual, auditoria Ponytail e inventário de atalhos
- [AGENTS.md](AGENTS.md) — regras para agentes de código (estilo Ponytail)
- [config.example.toml](config.example.toml) — parâmetros, áreas e categorias
- [rust/src/config.rs](rust/src/config.rs) — formato e validação da configuração
- [rust/src/jd.rs](rust/src/jd.rs) — regras de numeração
- [rust/src/plan.rs](rust/src/plan.rs) — planejamento e cobertura de testes
- [CMakeLists.txt](CMakeLists.txt) — arquitetura de compilação
- [.github/workflows/ci.yml](.github/workflows/ci.yml) — validação automatizada
- [Pull requests](https://github.com/Borussia80/structura/pulls) — revisão das alterações

## Aviso e licença

**Uso experimental.** Teste com dados descartáveis e mantenha cópia de segurança antes de organizar arquivos reais. O MVP opera apenas com arquivos locais, não trata nomes não UTF-8, contém textos fixos em português e não oferece desfazer atômico de lotes. A trava de arquivo depende de `flock`, que pode não ser respeitada em alguns sistemas de arquivos de rede. Não mesclar antes da homologação no Dolphin real.

Distribuído sob a licença **GPL-3.0-or-later**; consulte [LICENSE](LICENSE).
