<h1 align="center">
  <img src="docs/assets/readme/banner.svg" alt="Structura · Organização nativa de arquivos no KDE Dolphin" width="1000">
</h1>

<p align="center"><strong>Organize seus arquivos com PARA e Johnny.Decimal, diretamente no Dolphin</strong></p>

<p align="center">
  <a href="#sobre-o-structura"><img alt="MVP v0.1.1 experimental" src="https://img.shields.io/badge/MVP-v0.1.1-176b94?style=flat-square"></a>
  <a href="rust/Cargo.toml"><img alt="Núcleo em Rust" src="https://img.shields.io/badge/n%C3%BAcleo-Rust-b7410e?style=flat-square"></a>
  <a href="CMakeLists.txt"><img alt="Integração KDE Frameworks 6" src="https://img.shields.io/badge/integra%C3%A7%C3%A3o-KF6-3daee9?style=flat-square"></a>
  <a href="https://github.com/Borussia80/structura/actions/workflows/ci.yml"><img alt="CI Fedora e KF6" src="https://img.shields.io/badge/CI-Fedora%2044-277da3?style=flat-square"></a>
  <a href="LICENSE"><img alt="GPL-3.0-or-later" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0--or--later-52616e?style=flat-square"></a>
</p>

<p align="center">
  <a href="#executar">Instalação</a> ·
  <a href="#exemplos">Exemplos</a> ·
  <a href="#documentação">Documentação</a>
</p>

## Sobre o Structura

Plugin nativo do **KDE Dolphin** para organizar arquivos e pastas no sistema de arquivos local, combinando uma estrutura **PARA** (Projetos, Áreas, Recursos e Arquivo) com a numeração **Johnny.Decimal**. A Entrada funciona como caixa de triagem; o núcleo em Rust planeja os destinos e os IDs, enquanto a integração C++/KF6 executa as operações via KIO.

O objetivo é reduzir o esforço de arquivamento sem substituir o gerenciador de arquivos. Os documentos permanecem acessíveis pelo Dolphin e por qualquer outra ferramenta do sistema de arquivos.

*Native KDE Dolphin plugin for file organization using PARA and Johnny.Decimal, built with Rust, C++ and KDE Frameworks 6.*

> **Situação: MVP v0.1.1 experimental, em revisão.** O núcleo contém 21 testes de lógica. A CI da v0.1.0 passou em Fedora 44/KF6; a versão 0.1.1 requer nova CI e homologação no Dolphin/Plasma 6 real. A [auditoria técnica](docs/AUDIT_V0.1.1.md) identificou bloqueios de aceite ainda em aberto. Consulte [Validação](#validação) antes de utilizar o plugin com dados reais.

![Etapas da organização: capturar, classificar, numerar e mover](docs/assets/readme/processo.svg)

## Conteúdo

- [Recursos](#recursos)
- [Estrutura de organização](#estrutura-de-organização)
- [Executar](#executar)
- [Exemplos](#exemplos)
- [Fluxo de trabalho](#fluxo-de-trabalho)
- [Estrutura](#estrutura)
- [Validação](#validação)
- [Roadmap](#roadmap)
- [Documentação](#documentação)
- [Aviso e licença](#aviso-e-licença)

## Recursos

![Organização no Dolphin: menu de contexto, IDs e emblemas](docs/assets/readme/recursos.svg)

### Menu de contexto

| Ação | Comportamento no MVP |
|---|---|
| Criar estrutura PARA + Johnny.Decimal | Cria a árvore inicial em `~/Structura` (ou raiz configurada) e o arquivo de configuração, quando ausente |
| Arquivar em → área → categoria | Planeja a movimentação e, com `auto_id = true`, atribui ID na categoria de destino |
| Mover para a Entrada | Move para a categoria de triagem e, por padrão, remove o prefixo de ID reconhecido |
| Atribuir ID Johnny.Decimal | Numera os itens elegíveis no lugar; não renumera os que já têm ID da categoria |
| Abrir espaço de trabalho | Abre a raiz configurada |
| Configurar Structura… | Abre o TOML no aplicativo associado |

O KIO é responsável pelas operações de arquivo, progresso, erro e registro para desfazer. Em operações com vários itens, o desfazer funciona por movimento; a operação em lote não é atômica.

### Emblemas

| Estado | Ícone temático |
|---|---|
| Item na Entrada, aguardando triagem | `emblem-important` |
| Item sem ID ou com prefixo incompatível (se `renumber_on_move = true`) | `emblem-warning` |
| Item com ID da categoria | Sem emblema adicional |

Os emblemas são fornecidos pelo tema de ícones do KDE. A imagem acima é uma representação conceitual, não uma captura do Dolphin em execução.

## Estrutura de organização

O perfil inicial combina faixas de área e categorias de dois dígitos. Um ID de item contém a categoria e o número sequencial, por exemplo `11.04 Proposta.pdf`.

```text
~/Structura/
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

A v0.1.1 adiciona proteção das pastas estruturais por caminho, prévia para planos com pelo menos dois movimentos, distinção de configuração inválida e reservas de destinos por processo. Essas proteções possuem limitações documentadas na [auditoria técnica](docs/AUDIT_V0.1.1.md).

A configuração local fica em `$XDG_CONFIG_HOME/structura/config.toml` (por padrão, `~/.config/structura/config.toml`). A raiz, o perfil, a Entrada e a numeração automática são configuráveis; veja [config.example.toml](config.example.toml). O plugin relê a configuração quando sua data de modificação muda.

## Executar

### Fedora / KDE Plasma 6

Enquanto o PR inicial não estiver mesclado, clone a branch de desenvolvimento com `git clone -b feat/dolphin-plugin https://github.com/Borussia80/structura.git`, ou execute o comando de troca de branch indicado abaixo.

Requisitos: Qt 6.6 ou superior, KDE Frameworks 6, CMake 3.22 ou superior, toolchain Rust/Cargo e compilador C++.

```bash
git clone https://github.com/Borussia80/structura.git
cd structura
# Enquanto o PR inicial estiver em revisão, execute também:
# git switch feat/dolphin-plugin

sudo dnf install git cmake make gcc-c++ extra-cmake-modules \
  qt6-qtbase-devel kf6-kio-devel kf6-kcoreaddons-devel \
  kf6-kjobwidgets-devel rust cargo

cargo test --locked --manifest-path rust/Cargo.toml
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build -j$(nproc)
sudo cmake --install build
```

A primeira compilação obtém o [Corrosion](https://github.com/corrosion-rs/corrosion) e compila as dependências Rust; é necessário acesso à rede.

Reinicie o Dolphin após a instalação e confira se **Structura** está habilitado em **Configurar → Menus de contexto**. Os emblemas são carregados pelo plugin de overlay.

### Desenvolvimento sem instalar no sistema

```bash
cmake -S . -B build/local -DCMAKE_INSTALL_PREFIX="$HOME/.local"
cmake --build build/local && cmake --install build/local
QT_PLUGIN_PATH="$HOME/.local/lib64/qt6/plugins:$QT_PLUGIN_PATH" dolphin
```

O caminho de plugins pode variar conforme a distribuição e arquitetura. Feche instâncias anteriores do Dolphin antes de validar o plugin.

## Exemplos

| Operação | Origem | Resultado ilustrativo |
|---|---|---|
| Triagem | `Proposta.pdf` | `01 Entrada/Proposta.pdf` |
| Arquivamento | `Proposta.pdf` | `11 Ativos/11.01 Proposta.pdf` |
| Numerar no lugar | `11 Ativos/Relatório.pdf` | `11 Ativos/11.02 Relatório.pdf` |
| Transferência | `11.01 Proposta.pdf` | `41 Concluídos/41.01 Proposta.pdf` |
| Retorno à Entrada | `41.01 Proposta.pdf` | `01 Entrada/Proposta.pdf` |
| Conflito nominal na Entrada | `Nota.pdf` já existe | `Nota (2).pdf` |

Os números ilustram uma categoria de exemplo; a numeração real depende dos IDs existentes. `renumber_on_move = false` mantém o prefixo durante a transferência, mas ainda não garante unicidade global, não impede reatribuição manual e pode reutilizar o ID na origem. **Não usar como identificador permanente de engenharia** até resolver a auditoria.

## Fluxo de trabalho

1. **Preparar.** Em ambiente descartável, crie a estrutura e confira a configuração.
2. **Capturar.** Use a Entrada para reunir os itens ainda não classificados.
3. **Classificar.** Selecione os arquivos e escolha a área e a categoria de destino.
4. **Planejar e numerar.** O Rust calcula o nome, o destino e eventuais ajustes por conflito, de acordo com a configuração.
5. **Executar.** A camada C++ solicita o movimento pelo KIO. Confira o resultado e as mensagens de erro.
6. **Conferir.** Use os emblemas para localizar pendências; quando necessário, numere os itens no lugar ou desfaça o movimento.

![Arquitetura: Rust planeja, C++ integra, KIO executa](docs/assets/readme/arquitetura.svg)

## Estrutura

```text
rust/src/config.rs        configuração TOML, validação e cache
rust/src/jd.rs            interpretação, formatação e seleção de IDs
rust/src/plan.rs          planejamento de operações e regras de emblemas
rust/src/reserve.rs       reservas de destinos em memória durante jobs KIO
rust/src/lib.rs           API Rust exposta por cxx
src/structuraaction.*     menu de contexto e execução das operações via KIO
src/structuraoverlay.*    integração dos emblemas de ícones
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

O código do núcleo reúne 21 testes de IDs, conflitos de nomes, entrada, troca de categoria, emblemas e validação da configuração.

| Verificação | Estado |
|---|---|
| Núcleo Rust | 21 testes declarados; executar CI da v0.1.1 |
| Compilação e instalação em staging KF6 | CI da v0.1.0 aprovada; nova execução para v0.1.1 em [GitHub Actions](https://github.com/Borussia80/structura/actions) |
| Carregamento no Dolphin/Plasma 6 real | Pendente de homologação |
| Criação, arquivamento em lote, conflitos e desfazer em KDE real | Pendente de homologação |
| Segurança de pastas estruturais e concorrência na atribuição de IDs | Melhorias parciais na v0.1.1; bloqueios de aceite permanecem ([auditoria](docs/AUDIT_V0.1.1.md)) |

A CI não comprova, por si só, o funcionamento visual dos plugins ou a segurança de todas as operações de arquivo.

## Roadmap

| Versão | Escopo |
|---|---|
| v0.1.1 (MVP) | Estrutura PARA + Johnny.Decimal; correções parciais do parecer; menu, proteção lexical, reservas, prévia de lotes e configuração TOML |
| v0.2 | Completar proteção de pastas e resolução canônica, concorrência dos IDs, rastreabilidade e validação em Dolphin/KF6 |
| v0.3 | Configuração gráfica nativa, pesquisa e destinos recentes/favoritos, assistente de configuração |
| v1.0 | Pacote RPM, internacionalização, documentação e validação de distribuição |

As versões futuras são uma proposta de evolução, não funcionalidades implementadas.

## Documentação

- [CHANGELOG.md](CHANGELOG.md) — alterações por versão
- [docs/AUDIT_V0.1.1.md](docs/AUDIT_V0.1.1.md) — parecer de auditoria e bloqueios de aceite
- [config.example.toml](config.example.toml) — parâmetros, áreas e categorias
- [rust/src/config.rs](rust/src/config.rs) — formato e validação da configuração
- [rust/src/jd.rs](rust/src/jd.rs) — regras de numeração
- [rust/src/plan.rs](rust/src/plan.rs) — planejamento e cobertura de testes
- [CMakeLists.txt](CMakeLists.txt) — arquitetura de compilação
- [.github/workflows/ci.yml](.github/workflows/ci.yml) — validação automatizada
- [Pull requests](https://github.com/Borussia80/structura/pulls) — revisão das alterações

## Aviso e licença

**Uso experimental.** Teste com dados descartáveis e mantenha cópia de segurança antes de organizar arquivos reais. O MVP opera apenas com arquivos locais, não trata nomes não UTF-8, contém textos fixos em português e não oferece desfazer atômico de lotes. A v0.1.1 reduz alguns riscos, mas ainda não garante proteção por identidade física de caminho, unicidade dos IDs ou segurança em operações concorrentes. Não mesclar sem resolver os bloqueios descritos na auditoria.

Distribuído sob a licença **GPL-3.0-or-later**; consulte [LICENSE](LICENSE).
