// SPDX-License-Identifier: GPL-3.0-or-later
// Emblemas sobre os ícones: itens na Entrada e itens sem ID numa categoria.
#pragma once

#include <KOverlayIconPlugin>

class StructuraOverlay : public KOverlayIconPlugin
{
    Q_OBJECT
    // O Dolphin carrega overlays com QPluginLoader + qobject_cast, não com KPluginFactory.
    Q_PLUGIN_METADATA(IID "org.kde.overlayicon.structura")

public:
    explicit StructuraOverlay(QObject *parent = nullptr);
    QStringList getOverlays(const QUrl &item) override;
};
