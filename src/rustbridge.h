// Conversões entre tipos Qt e tipos do cxx (rust::String / rust::Vec).
#pragma once

// cxx.h primeiro: o header gerado só embute o que ele mesmo usa, e
// rust::Error (lançada quando uma função Rust retorna Err) fica de fora.
#include "rust/cxx.h"
#include "kedividek_bridge/lib.h"

#include <QString>
#include <QStringList>

namespace kedividek
{

inline rust::String toRust(const QString &s)
{
    const QByteArray utf8 = s.toUtf8();
    return rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size()));
}

inline rust::Vec<rust::String> toRust(const QStringList &list)
{
    rust::Vec<rust::String> v;
    v.reserve(static_cast<std::size_t>(list.size()));
    for (const QString &s : list) {
        v.push_back(toRust(s));
    }
    return v;
}

inline QString toQt(const rust::String &s)
{
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

} // namespace kedividek
