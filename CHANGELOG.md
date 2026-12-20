# Changelog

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
