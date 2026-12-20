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
#include <QDir>
#include <QFileInfo>
#include <QIcon>
#include <QMap>
#include <QMenu>
#include <QMessageBox>
#include <QPushButton>
#include <QUrl>

K_PLUGIN_CLASS_WITH_JSON(StructuraAction, "structuraaction.json")

using structura::toQt;
using structura::toRust;

namespace
{
// Mostrar no máximo esta quantidade de linhas no resumo da pré-visualização.
constexpr int PreviewLines = 12;

QString openUrlOf(const rust::String &path)
{
    return toQt(path);
}
} // namespace

StructuraAction::StructuraAction(QObject *parent, const QVariantList &)
    : KAbstractFileItemActionPlugin(parent)
{
}

void StructuraAction::guarded(const std::function<void()> &body)
{
    try {
        body();
    } catch (const rust::Error &e) {
        Q_EMIT error(QString::fromUtf8(e.what()));
    } catch (const std::exception &e) {
        Q_EMIT error(QStringLiteral("Structura: erro inesperado: %1").arg(QString::fromUtf8(e.what())));
    }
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

    const structura::Status status = structura::workspace_status();

    // Configuração inválida: não oferecer "Criar estrutura" (falharia), e sim o conserto.
    if (status.state == structura::State::ConfigError) {
        QAction *info = menu->addAction(QIcon::fromTheme(QStringLiteral("dialog-error")), QStringLiteral("Configuração inválida"));
        info->setEnabled(false);
        info->setToolTip(toQt(status.message));
        QAction *why = menu->addAction(QIcon::fromTheme(QStringLiteral("help-about")), QStringLiteral("Ver o erro"));
        const QString message = toQt(status.message);
        connect(why, &QAction::triggered, this, [window, message] {
            QMessageBox::warning(window, QStringLiteral("Structura"), message);
        });
        addWorkspaceShortcuts(menu);
        return {root};
    }

    if (status.state == structura::State::NotInitialized) {
        QAction *init = menu->addAction(QIcon::fromTheme(QStringLiteral("folder-new")), QStringLiteral("Criar estrutura PARA + Johnny.Decimal"));
        connect(init, &QAction::triggered, this, [this] {
            guarded([] {
                QDesktopServices::openUrl(QUrl::fromLocalFile(openUrlOf(structura::init_workspace())));
            });
        });
        return {root};
    }

    // Pastas do esqueleto (raiz, áreas, categorias) não entram em nenhuma ação.
    if (structura::contains_structural(toRust(paths))) {
        QAction *info = menu->addAction(QIcon::fromTheme(QStringLiteral("object-locked")), QStringLiteral("Pasta da estrutura: protegida"));
        info->setEnabled(false);
        info->setToolTip(QStringLiteral("Raiz, áreas e categorias não são movidas pelo Structura. Para alterá-las, edite a configuração."));
        menu->addSeparator();
        addWorkspaceShortcuts(menu);
        return {root};
    }

    // Ordem por frequência de uso: triagem, arquivamento, numeração.
    QAction *toInbox = menu->addAction(QIcon::fromTheme(QStringLiteral("mail-folder-inbox")), QStringLiteral("Mover para a Entrada"));
    connect(toInbox, &QAction::triggered, this, [this, paths, window] {
        guarded([&] {
            runPlan(structura::plan_file_into(toRust(paths), structura::inbox_path()), window, QStringLiteral("Mover para a Entrada"));
        });
    });

    addFileIntoMenu(menu, paths, parentWidget);

    // Só habilita "Atribuir ID" se houver algo a numerar na seleção.
    bool canAssign = false;
    try {
        canAssign = !structura::plan_assign_id(toRust(paths)).empty();
    } catch (const rust::Error &) {
    }
    QAction *assign = menu->addAction(QIcon::fromTheme(QStringLiteral("format-list-ordered")), QStringLiteral("Atribuir ID Johnny.Decimal"));
    assign->setEnabled(canAssign);
    connect(assign, &QAction::triggered, this, [this, paths, window] {
        guarded([&] {
            runPlan(structura::plan_assign_id(toRust(paths)), window, QStringLiteral("Atribuir ID Johnny.Decimal"));
        });
    });

    menu->addSeparator();
    addWorkspaceShortcuts(menu);
    return {root};
}

void StructuraAction::addWorkspaceShortcuts(QMenu *menu)
{
    QAction *open = menu->addAction(QIcon::fromTheme(QStringLiteral("folder-open")), QStringLiteral("Abrir espaço de trabalho"));
    connect(open, &QAction::triggered, this, [this] {
        guarded([] {
            QDesktopServices::openUrl(QUrl::fromLocalFile(toQt(structura::workspace_root())));
        });
    });
    QAction *config = menu->addAction(QIcon::fromTheme(QStringLiteral("configure")), QStringLiteral("Configurar Structura…"));
    config->setToolTip(QStringLiteral("Abre o config.toml no editor padrão"));
    connect(config, &QAction::triggered, this, [] {
        const QString file = toQt(structura::config_file());
        if (!QFileInfo::exists(file)) {
            // Ainda não existe (estrutura nunca criada): abre a pasta, que ao menos existe.
            QDir().mkpath(QFileInfo(file).absolutePath());
            QDesktopServices::openUrl(QUrl::fromLocalFile(QFileInfo(file).absolutePath()));
            return;
        }
        QDesktopServices::openUrl(QUrl::fromLocalFile(file));
    });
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
            const QString label = toQt(d.label);
            QAction *a = areaMenu->addAction(label);
            connect(a, &QAction::triggered, this, [this, paths, dest, label, win] {
                guarded([&] {
                    runPlan(structura::plan_file_into(toRust(paths), toRust(dest)), win, QStringLiteral("Arquivar em %1").arg(label));
                });
            });
        }
    } catch (const rust::Error &e) {
        fileMenu->setEnabled(false);
        fileMenu->setToolTip(QString::fromUtf8(e.what()));
    }
}

template<typename Plan>
void StructuraAction::runPlan(const Plan &plan, QWidget *window, const QString &title)
{
    if (plan.empty()) {
        return;
    }

    // Lote: mostrar o que vai acontecer antes de mexer em qualquer arquivo.
    if (plan.size() > 1) {
        QStringList lines;
        for (const structura::PlannedMove &m : plan) {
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

        QMessageBox box(window);
        box.setIcon(QMessageBox::Question);
        box.setWindowTitle(title);
        box.setText(QStringLiteral("%1 itens serão movidos ou renomeados:").arg(lines.size()));
        box.setInformativeText(summary);
        if (lines.size() > PreviewLines) {
            box.setDetailedText(lines.join(QLatin1Char('\n')));
        }
        box.setStandardButtons(QMessageBox::Ok | QMessageBox::Cancel);
        box.button(QMessageBox::Ok)->setText(QStringLiteral("Confirmar"));
        box.setDefaultButton(QMessageBox::Ok);
        if (box.exec() != QMessageBox::Ok) {
            return;
        }
    }

    // Cada movimento vira um KIO::CopyJob: progresso, tratamento de erro,
    // movimento entre partições e Ctrl+Z (FileUndoManager) de graça.
    // O destino fica reservado no núcleo até o job terminar, para que um plano
    // feito enquanto isso não escolha o mesmo ID.
    for (const structura::PlannedMove &m : plan) {
        const QString to = toQt(m.to);
        structura::reserve_target(m.to);
        KIO::CopyJob *job = KIO::moveAs(QUrl::fromLocalFile(toQt(m.from)), QUrl::fromLocalFile(to));
        connect(job, &KJob::result, job, [to] {
            structura::release_target(toRust(to));
        });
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
