# Structura para Dolphin (MVP)

Native KDE Dolphin plugin for intelligent file organization using PARA and Johnny.Decimal. Built with Rust, C++ and KDE Frameworks 6.

> Seus arquivos organizados. Seu trabalho retomado.

Plugin do Dolphin (KDE Plasma 6) que organiza arquivos no perfil **PARA + Johnny.Decimal**.
A lógica fica em **Rust**, exposta ao C++ com [`cxx`](https://cxx.rs). Uma camada fina em
C++/KF6 integra com o Dolphin.

## O que o MVP faz

**Menu de contexto → Structura**

| Ação | O que acontece |
|---|---|
| Criar estrutura PARA + Johnny.Decimal | Aparece só antes da primeira vez. Cria `~/Structura` e o `config.toml` |
| Arquivar em ▸ área ▸ categoria | Move os itens e já atribui o próximo ID (`11.04 Proposta.pdf`). Se o item já tinha ID de outra categoria, ele é trocado |
| Mover para a Entrada | Manda para `01 Entrada` e remove o ID antigo |
| Atribuir ID Johnny.Decimal | Numera no lugar os itens soltos de uma categoria. Fica desabilitado quando não há nada a numerar |
| Abrir espaço de trabalho / Editar configuração | Atalhos |

Todas as movimentações passam pelo **KIO**: barra de progresso, erros do próprio Dolphin,
movimento entre partições e **Ctrl+Z para desfazer**.

**Emblemas nos ícones**

- ⚠ `emblem-important`: item na Entrada, aguardando triagem
- ⚠ `emblem-warning`: item solto (sem ID) dentro de uma categoria

## Estrutura padrão

```
~/Structura
├── 00-09 Sistema/01 Entrada
├── 10-19 Projetos/11 Ativos, 12 Em espera
├── 20-29 Áreas/21 Trabalho, 22 Pessoal
├── 30-39 Recursos/31 Referências, 32 Modelos
└── 40-49 Arquivo/41 Concluídos
```

Para mudar a raiz, as áreas e as categorias, edite `~/.config/structura/config.toml`
(veja `config.example.toml`). O plugin relê o arquivo sozinho quando ele muda.

## Compilar e instalar (Fedora)

```bash
sudo dnf install cmake gcc-c++ extra-cmake-modules \
    qt6-qtbase-devel kf6-kio-devel kf6-kcoreaddons-devel kf6-kjobwidgets-devel \
    rust cargo

cmake -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build -j$(nproc)
sudo cmake --install build

kquitapp6 dolphin; dolphin &
```

No Dolphin, abra **Configurar → Menus de contexto** e confirme que **Structura** está
marcado. Os emblemas carregam automaticamente.

> A primeira compilação baixa o [Corrosion](https://github.com/corrosion-rs/corrosion)
> (integração Cargo ↔ CMake) e compila o `cxxbridge`, então leva alguns minutos.

### Sem instalar no sistema (desenvolvimento)

```bash
cmake -B build -DCMAKE_INSTALL_PREFIX=$HOME/.local
cmake --build build && cmake --install build
QT_PLUGIN_PATH=$HOME/.local/lib64/qt6/plugins:$QT_PLUGIN_PATH dolphin
```

## Testes

```bash
cd rust && cargo test
```

São 16 testes da lógica: IDs, conflitos de nome, troca de ID, Entrada, emblemas e validação da config.

## Arquitetura

```
rust/src/
  config.rs   config.toml, perfil padrão, cache por mtime
  jd.rs       regras Johnny.Decimal (parse, próximo ID)
  plan.rs     calcula as movimentações sem executar nada
  lib.rs      #[cxx::bridge]: API exposta ao C++
src/
  structuraaction.*   KAbstractFileItemActionPlugin (menu), executa o plano via KIO
  structuraoverlay.*  KOverlayIconPlugin (emblemas)
  rustbridge.h        conversões QString ↔ rust::String
```

O Rust **planeja** e o C++ **executa**. A lógica fica testável sem KDE, e o Dolphin
continua dono das operações de arquivo (desfazer, progresso, permissões).

## Estado da validação

MVP experimental. O núcleo Rust e a integração C++ foram testados anteriormente em ambiente KF5 adaptado; a compilação e a integração reais com KF6 ainda precisam de homologação. Não utilizar em acervos de produção sem cópia de segurança.

## Limitações conhecidas do MVP

- Só funciona com arquivos locais (não com `smb://`, `sftp://` etc.).
- Ao arquivar vários itens, o Ctrl+Z desfaz um movimento por vez.
- Os textos estão fixos em português (ainda sem i18n/KI18n).
- Nomes de arquivo que não são UTF-8 válido não são tratados.

## Licença

GPL-3.0-or-later
