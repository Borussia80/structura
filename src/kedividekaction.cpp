// SPDX-License-Identifier: GPL-3.0-or-later
#include "kedividekaction.h"
#include "rustbridge.h"

#include <KFileItem>
#include <KIO/CopyJob>
#include <KIO/FileUndoManager>
#include <KJobUiDelegate>
#include <KJobWidgets>
#include <KPluginFactory>

#include <QAction>
#include <QDesktopServices>
#include <QDir>
#include <QFileInfo>
#include <QIcon>
#include <QMap>
#include <QMenu>
#include <QMessageBox>
#include <QPushButton>
#include <QUrl>

K_PLUGIN_CLASS_WITH_JSON(KedividekAction, "kedividekaction.json")

using kedividek::toQt;
using kedividek::toRust;

namespace
{
// Mostrar no máximo esta quantidade de linhas no resumo da pré-visualização.
constexpr int PreviewLines = 12;

} // namespace

KedividekAction::KedividekAction(QObject *parent, const QVariantList &)
    : KAbstractFileItemActionPlugin(parent)
{
}

void KedividekAction::guarded(const std::function<void()> &body)
{
    try {
        body();
    } catch (const rust::Error &e) {
        Q_EMIT error(QString::fromUtf8(e.what()));
    } catch (const std::exception &e) {
        Q_EMIT error(QStringLiteral("Kedividek: erro inesperado: %1").arg(QString::fromUtf8(e.what())));
    }
}

QList<QAction *> KedividekAction::actions(const KFileItemListProperties &fileItemInfos, QWidget *parentWidget)
{
    // shortcut: só arquivos locais (nada de smb://, sftp://); usar as URLs do KIO no núcleo
    // se alguém precisar organizar pastas de rede.
    QStringList paths;
    const KFileItemList items = fileItemInfos.items();
    for (const KFileItem &item : items) {
        const QString local = item.localPath();
        if (local.isEmpty()) {
            return {};
        }
        paths << local;
    }
    if (paths.isEmpty()) {
        return {};
    }

    auto *menu = new QMenu(parentWidget);
    auto *root = new QAction(QIcon::fromTheme(QStringLiteral("view-list-tree")), QStringLiteral("Kedividek"), parentWidget);
    root->setMenu(menu);
    const QPointer<QWidget> window = parentWidget;

    const kedividek::Status status = kedividek::workspace_status();

    // Configuração inválida: não oferecer "Criar estrutura" (falharia), e sim o conserto.
    if (status.state == kedividek::State::ConfigError) {
        QAction *info = menu->addAction(QIcon::fromTheme(QStringLiteral("dialog-error")), QStringLiteral("Configuração inválida"));
        info->setEnabled(false);
        info->setToolTip(toQt(status.message));
        QAction *why = menu->addAction(QIcon::fromTheme(QStringLiteral("help-about")), QStringLiteral("Ver o erro"));
        const QString message = toQt(status.message);
        connect(why, &QAction::triggered, this, [window, message] {
            // A mensagem pode conter caminhos e nomes digitados pelo usuário: nunca
            // deixar o Qt adivinhar rich text (Qt::AutoText).
            QMessageBox box(QMessageBox::Warning, QStringLiteral("Kedividek"), message, QMessageBox::Ok, window);
            box.setTextFormat(Qt::PlainText);
            box.exec();
        });
        addWorkspaceShortcuts(menu);
        return {root};
    }

    if (status.state == kedividek::State::NotInitialized) {
        QAction *init = menu->addAction(QIcon::fromTheme(QStringLiteral("folder-new")), QStringLiteral("Criar estrutura PARA + Johnny.Decimal"));
        connect(init, &QAction::triggered, this, [this] {
            guarded([] {
                QDesktopServices::openUrl(QUrl::fromLocalFile(toQt(kedividek::init_workspace())));
            });
        });
        return {root};
    }

    // Estrutura incompleta: a configuração ganhou categorias ou pastas foram apagadas.
    if (status.state == kedividek::State::Incomplete) {
        QAction *complete = menu->addAction(QIcon::fromTheme(QStringLiteral("folder-new")),
                                            QStringLiteral("Completar estrutura (%1 pasta(s) faltando)").arg(toQt(status.message)));
        connect(complete, &QAction::triggered, this, [this] {
            guarded([] {
                kedividek::init_workspace();
            });
        });
        menu->addSeparator();
    }

    // IDs duplicados (criados fora do Kedividek): avisar, sem bloquear o uso.
    const rust::Vec<rust::String> duplicates = kedividek::duplicate_ids();
    if (!duplicates.empty()) {
        QStringList dup;
        for (const rust::String &d : duplicates) {
            dup << toQt(d);
        }
        QAction *warn = menu->addAction(QIcon::fromTheme(QStringLiteral("data-warning")),
                                        QStringLiteral("IDs duplicados: %1").arg(dup.mid(0, 3).join(QStringLiteral(", ")) + (dup.size() > 3 ? QStringLiteral("…") : QString())));
        warn->setEnabled(false);
        warn->setToolTip(QStringLiteral("Itens diferentes com o mesmo ID: %1. Renomeie um deles.").arg(dup.join(QStringLiteral(", "))));
        menu->addSeparator();
    }

    // Pastas do esqueleto (raiz, áreas, categorias) e o que as contém não entram em nenhuma ação.
    if (kedividek::contains_structural(toRust(paths))) {
        QAction *info = menu->addAction(QIcon::fromTheme(QStringLiteral("object-locked")), QStringLiteral("Pasta da estrutura: protegida"));
        info->setEnabled(false);
        info->setToolTip(QStringLiteral("Raiz, áreas, categorias e as pastas que contêm o espaço de trabalho não são movidas pelo Kedividek. Para alterá-las, edite a configuração."));
        menu->addSeparator();
        addWorkspaceShortcuts(menu);
        return {root};
    }

    // Ordem por frequência de uso: triagem, arquivamento, numeração.
    QAction *toInbox = menu->addAction(QIcon::fromTheme(QStringLiteral("mail-folder-inbox")), QStringLiteral("Mover para a Entrada"));
    connect(toInbox, &QAction::triggered, this, [this, paths, window] {
        guarded([&] {
            runPlan(kedividek::plan_file_into(toRust(paths), kedividek::inbox_path()), window, QStringLiteral("Mover para a Entrada"));
        });
    });

    addFileIntoMenu(menu, paths, parentWidget);

    // Só habilita "Atribuir ID" se houver algo a numerar na seleção.
    bool canAssign = false;
    try {
        canAssign = !kedividek::plan_assign_id(toRust(paths)).empty();
    } catch (const rust::Error &) {
    }
    QAction *assign = menu->addAction(QIcon::fromTheme(QStringLiteral("format-list-ordered")), QStringLiteral("Atribuir ID Johnny.Decimal"));
    assign->setEnabled(canAssign);
    connect(assign, &QAction::triggered, this, [this, paths, window] {
        guarded([&] {
            runPlan(kedividek::plan_assign_id(toRust(paths)), window, QStringLiteral("Atribuir ID Johnny.Decimal"));
        });
    });

    menu->addSeparator();
    addWorkspaceShortcuts(menu);
    return {root};
}

void KedividekAction::addWorkspaceShortcuts(QMenu *menu)
{
    QAction *open = menu->addAction(QIcon::fromTheme(QStringLiteral("folder-open")), QStringLiteral("Abrir espaço de trabalho"));
    connect(open, &QAction::triggered, this, [this] {
        guarded([] {
            QDesktopServices::openUrl(QUrl::fromLocalFile(toQt(kedividek::workspace_root())));
        });
    });
    QAction *config = menu->addAction(QIcon::fromTheme(QStringLiteral("configure")), QStringLiteral("Configurar Kedividek…"));
    config->setToolTip(QStringLiteral("Abre o config.toml no editor padrão"));
    connect(config, &QAction::triggered, this, [] {
        const QString file = toQt(kedividek::config_file());
        if (!QFileInfo::exists(file)) {
            // Ainda não existe (estrutura nunca criada): abre a pasta, que ao menos existe.
            QDir().mkpath(QFileInfo(file).absolutePath());
            QDesktopServices::openUrl(QUrl::fromLocalFile(QFileInfo(file).absolutePath()));
            return;
        }
        QDesktopServices::openUrl(QUrl::fromLocalFile(file));
    });
}

void KedividekAction::addFileIntoMenu(QMenu *menu, const QStringList &paths, QWidget *window)
{
    QMenu *fileMenu = menu->addMenu(QIcon::fromTheme(QStringLiteral("document-save-as")), QStringLiteral("Arquivar em"));
    const QPointer<QWidget> win = window;
    try {
        QMap<QString, QMenu *> areaMenus;
        for (const kedividek::Destination &d : kedividek::destinations()) {
            const QString area = toQt(d.area);
            QMenu *&areaMenu = areaMenus[area];
            if (!areaMenu) {
                areaMenu = fileMenu->addMenu(QIcon::fromTheme(QStringLiteral("folder")), area);
            }
            const QString dest = toQt(d.path);
            const QString label = toQt(d.label);
            QAction *a = areaMenu->addAction(label);
            connect(a, &QAction::triggered, this, [this, paths, dest, label, win] {
                guarded([&] {
                    runPlan(kedividek::plan_file_into(toRust(paths), toRust(dest)), win, QStringLiteral("Arquivar em %1").arg(label));
                });
            });
        }
    } catch (const rust::Error &e) {
        fileMenu->setEnabled(false);
        fileMenu->setToolTip(QString::fromUtf8(e.what()));
    }
}

void KedividekAction::runPlan(const rust::Vec<kedividek::PlannedMove> &plan, QWidget *window, const QString &title)
{
    if (plan.empty()) {
        return;
    }

    // Lote: mostrar o que vai acontecer antes de mexer em qualquer arquivo.
    if (plan.size() > 1) {
        QStringList lines;
        for (const kedividek::PlannedMove &m : plan) {
            const QFileInfo from(toQt(m.from));
            const QFileInfo to(toQt(m.to));
            const bool sameDir = from.absolutePath() == to.absolutePath();
            lines << (sameDir ? QStringLiteral("%1  →  %2").arg(from.fileName(), to.fileName())
                              : QStringLiteral("%1  →  %2/%3").arg(from.fileName(), to.dir().dirName(), to.fileName()));
        }
        QString summary = lines.mid(0, PreviewLines).join(QLatin1Char('\n'));
        if (lines.size() > PreviewLines) {
            summary += QStringLiteral("\n… e mais %1").arg(lines.size() - PreviewLines);
        }
        summary += QStringLiteral("\n\nCtrl+Z desfaz um item por vez.");

        QMessageBox box(window);
        box.setIcon(QMessageBox::Question);
        box.setWindowTitle(title);
        // Nomes de arquivo nunca são interpretados como HTML/rich text.
        box.setTextFormat(Qt::PlainText);
        box.setText(QStringLiteral("%1 itens serão movidos ou renomeados:").arg(lines.size()));
        box.setInformativeText(summary);
        if (lines.size() > PreviewLines) {
            box.setDetailedText(lines.join(QLatin1Char('\n')));
        }
        box.setStandardButtons(QMessageBox::Ok | QMessageBox::Cancel);
        box.button(QMessageBox::Ok)->setText(QStringLiteral("Confirmar"));
        box.setDefaultButton(QMessageBox::Cancel);
        box.setEscapeButton(QMessageBox::Cancel);
        if (box.exec() != QMessageBox::Ok) {
            return;
        }
    }

    // Confirmação transacional: revalida o plano contra o disco e o registro de IDs,
    // sob trava exclusiva entre processos, e registra os IDs emitidos. Se a pasta
    // mudou desde a pré-visualização, lança rust::Error e NADA é executado.
    kedividek::commit_plan(plan);

    // shortcut: um job por item, então Ctrl+Z desfaz um item por vez; usar um único
    // KIO::move por pasta de destino se pedirem desfazer o lote inteiro.
    // Cada movimento vira um KIO::CopyJob: progresso, tratamento de erro,
    // movimento entre partições e Ctrl+Z (FileUndoManager) de graça.
    // Se um job falhar, o ID já registrado fica queimado (nunca é reutilizado).
    for (const kedividek::PlannedMove &m : plan) {
        KIO::CopyJob *job = KIO::moveAs(QUrl::fromLocalFile(toQt(m.from)), QUrl::fromLocalFile(toQt(m.to)));
        if (window) {
            KJobWidgets::setWindow(job, window);
        }
        if (job->uiDelegate()) {
            job->uiDelegate()->setAutoErrorHandlingEnabled(true);
        }
        KIO::FileUndoManager::self()->recordCopyJob(job);
    }
}

#include "kedividekaction.moc"
