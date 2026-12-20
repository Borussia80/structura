// SPDX-License-Identifier: GPL-3.0-or-later
// Menu de contexto "Structura" no Dolphin.
#pragma once

#include "rustbridge.h"

#include <KAbstractFileItemActionPlugin>
#include <KFileItemListProperties>

#include <QList>
#include <QPointer>
#include <QStringList>
#include <QVariantList>

#include <functional>

class QAction;
class QMenu;
class QWidget;

class StructuraAction : public KAbstractFileItemActionPlugin
{
    Q_OBJECT

public:
    StructuraAction(QObject *parent, const QVariantList &args);
    QList<QAction *> actions(const KFileItemListProperties &fileItemInfos, QWidget *parentWidget) override;

private:
    void addFileIntoMenu(QMenu *menu, const QStringList &paths, QWidget *window);
    void addWorkspaceShortcuts(QMenu *menu);

    // Executa `body`; qualquer rust::Error vira mensagem de erro no Dolphin.
    // Nenhuma exceção pode escapar para o laço de eventos do Qt: derrubaria o Dolphin.
    void guarded(const std::function<void()> &body);

    void runPlan(const rust::Vec<structura::PlannedMove> &plan, QWidget *window, const QString &title);
};
