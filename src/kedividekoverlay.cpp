// SPDX-License-Identifier: GPL-3.0-or-later
#include "kedividekoverlay.h"
#include "rustbridge.h"

#include <QUrl>

KedividekOverlay::KedividekOverlay(QObject *parent)
    : KOverlayIconPlugin(parent)
{
}

QStringList KedividekOverlay::getOverlays(const QUrl &item)
{
    // Caminho quente: chamado para cada item visível. O Rust guarda a config
    // em cache (só um stat() no config.toml) e faz comparações de caminho/nome.
    if (!item.isLocalFile()) {
        return {};
    }
    QStringList result;
    for (const rust::String &icon : kedividek::overlays_for(kedividek::toRust(item.toLocalFile()))) {
        result << kedividek::toQt(icon);
    }
    return result;
}

#include "moc_kedividekoverlay.cpp"
