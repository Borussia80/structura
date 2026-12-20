// SPDX-License-Identifier: GPL-3.0-or-later
// Menu de contexto "Structura" no Dolphin.
#pragma once

#include <KAbstractFileItemActionPlugin>
#include <KFileItemListProperties>

#include <QList>
#include <QPointer>
#include <QStringList>
#include <QVariantList>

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
    void fileInto(const QStringList &paths, const QString &destination, QWidget *window);
    void assignIds(const QStringList &paths, QWidget *window);
    void initWorkspace(QWidget *window);

    template<typename Plan>
    void runPlan(const Plan &plan, QWidget *window);
};
