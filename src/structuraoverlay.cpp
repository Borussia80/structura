// SPDX-License-Identifier: GPL-3.0-or-later
#include "structuraoverlay.h"
#include "rustbridge.h"

#include <QUrl>

StructuraOverlay::StructuraOverlay(QObject *parent)
    : KOverlayIconPlugin(parent)
{
}

QStringList StructuraOverlay::getOverlays(const QUrl &item)
{
    // Caminho quente: chamado para cada item visível. O Rust guarda a config
    // em cache (só um stat() no config.toml) e faz comparações de caminho/nome.
    if (!item.isLocalFile()) {
        return {};
    }
    QStringList result;
    for (const rust::String &icon : structura::overlays_for(structura::toRust(item.toLocalFile()))) {
        result << structura::toQt(icon);
    }
    return result;
}

#include "moc_structuraoverlay.cpp"
