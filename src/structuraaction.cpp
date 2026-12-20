// SPDX-License-Identifier: GPL-3.0-or-later
#include "structuraaction.h"
#include "rustbridge.h"

#include <KFileItem>
#include <KIO/CopyJob>
#include <KIO/FileUndoManager>
#include <KJobUiDelegate>
#include <KJobWidgets>
#include <KPluginFactory>

#include <QAction>
#include <QDesktopServices>
#include <QIcon>
#include <QMap>
#include <QMenu>
#include <QUrl>

K_PLUGIN_CLASS_WITH_JSON(StructuraAction, "structuraaction.json")

using structura::toQt;
using structura::toRust;

StructuraAction::StructuraAction(QObject *parent, const QVariantList &)
    : KAbstractFileItemActionPlugin(parent)
{
}

QList<QAction *> StructuraAction::actions(const KFileItemListProperties &fileItemInfos, QWidget *parentWidget)
{
    // O MVP trabalha só com arquivos locais (nada de smb://, sftp:// etc.).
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
    auto *root = new QAction(QIcon::fromTheme(QStringLiteral("view-list-tree")), QStringLiteral("Structura"), parentWidget);
    root->setMenu(menu);
    const QPointer<QWidget> window = parentWidget;

    if (!structura::is_initialized()) {
        QAction *init = menu->addAction(QIcon::fromTheme(QStringLiteral("folder-new")), QStringLiteral("Criar estrutura PARA + Johnny.Decimal"));
        connect(init, &QAction::triggered, this, [this, window] {
            initWorkspace(window);
        });
        return {root};
    }

    addFileIntoMenu(menu, paths, parentWidget);

    QAction *toInbox = menu->addAction(QIcon::fromTheme(QStringLiteral("mail-folder-inbox")), QStringLiteral("Mover para a Entrada"));
    connect(toInbox, &QAction::triggered, this, [this, paths, window] {
        try {
            fileInto(paths, toQt(structura::inbox_path()), window);
        } catch (const rust::Error &e) {
            Q_EMIT error(QString::fromUtf8(e.what()));
        }
    });

    // Só habilita "Atribuir ID" se houver algo a numerar na seleção.
    bool canAssign = false;
    try {
        canAssign = !structura::plan_assign_id(toRust(paths)).empty();
    } catch (const rust::Error &) {
    }
    QAction *assign = menu->addAction(QIcon::fromTheme(QStringLiteral("format-list-ordered")), QStringLiteral("Atribuir ID Johnny.Decimal"));
    assign->setEnabled(canAssign);
    connect(assign, &QAction::triggered, this, [this, paths, window] {
        assignIds(paths, window);
    });

    menu->addSeparator();
    QAction *open = menu->addAction(QIcon::fromTheme(QStringLiteral("folder-open")), QStringLiteral("Abrir espaço de trabalho"));
    connect(open, &QAction::triggered, this, [] {
        QDesktopServices::openUrl(QUrl::fromLocalFile(toQt(structura::workspace_root())));
    });
    QAction *config = menu->addAction(QIcon::fromTheme(QStringLiteral("configure")), QStringLiteral("Editar configuração"));
    connect(config, &QAction::triggered, this, [] {
        QDesktopServices::openUrl(QUrl::fromLocalFile(toQt(structura::config_file())));
    });

    return {root};
}

void StructuraAction::addFileIntoMenu(QMenu *menu, const QStringList &paths, QWidget *window)
{
    QMenu *fileMenu = menu->addMenu(QIcon::fromTheme(QStringLiteral("document-save-as")), QStringLiteral("Arquivar em"));
    const QPointer<QWidget> win = window;
    try {
        QMap<QString, QMenu *> areaMenus;
        for (const structura::Destination &d : structura::destinations()) {
            const QString area = toQt(d.area);
            QMenu *&areaMenu = areaMenus[area];
            if (!areaMenu) {
                areaMenu = fileMenu->addMenu(QIcon::fromTheme(QStringLiteral("folder")), area);
            }
            const QString dest = toQt(d.path);
            QAction *a = areaMenu->addAction(toQt(d.label));
            connect(a, &QAction::triggered, this, [this, paths, dest, win] {
                fileInto(paths, dest, win);
            });
        }
    } catch (const rust::Error &e) {
        fileMenu->setEnabled(false);
        fileMenu->setToolTip(QString::fromUtf8(e.what()));
    }
}

void StructuraAction::fileInto(const QStringList &paths, const QString &destination, QWidget *window)
{
    try {
        runPlan(structura::plan_file_into(toRust(paths), toRust(destination)), window);
    } catch (const rust::Error &e) {
        Q_EMIT error(QString::fromUtf8(e.what()));
    }
}

void StructuraAction::assignIds(const QStringList &paths, QWidget *window)
{
    try {
        runPlan(structura::plan_assign_id(toRust(paths)), window);
    } catch (const rust::Error &e) {
        Q_EMIT error(QString::fromUtf8(e.what()));
    }
}

void StructuraAction::initWorkspace(QWidget *window)
{
    Q_UNUSED(window)
    try {
        const QString root = toQt(structura::init_workspace());
        QDesktopServices::openUrl(QUrl::fromLocalFile(root));
    } catch (const rust::Error &e) {
        Q_EMIT error(QString::fromUtf8(e.what()));
    }
}

template<typename Plan>
void StructuraAction::runPlan(const Plan &plan, QWidget *window)
{
    // Cada movimento vira um KIO::CopyJob: progresso, tratamento de erro,
    // movimento entre partições e Ctrl+Z (FileUndoManager) de graça.
    for (const structura::PlannedMove &m : plan) {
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

#include "structuraaction.moc"
