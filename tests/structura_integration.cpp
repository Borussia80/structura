// SPDX-License-Identifier: GPL-3.0-or-later
// Testes de integração: carregam os plugins compilados (os mesmos .so que o Dolphin
// carrega) e exercitam menu, emblemas, prévia, confirmação, KIO e desfazer.
//
// Cada teste roda num HOME temporário próprio. Rodar com QT_QPA_PLATFORM=offscreen.

#include <KAbstractFileItemActionPlugin>
#include <KFileItem>
#include <KFileItemListProperties>
#include <KIO/FileUndoManager>
#include <KOverlayIconPlugin>
#include <KPluginFactory>
#include <KPluginMetaData>

#include <QAbstractButton>
#include <QPushButton>
#include <QAction>
#include <QApplication>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QMenu>
#include <QMessageBox>
#include <QPluginLoader>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>
#include <QTimer>

#include <fcntl.h>
#include <sys/file.h>
#include <unistd.h>

#include <functional>
#include <memory>

namespace
{
const QString Ativos = QStringLiteral("Structura/10-19 Projetos/11 Ativos");
const QString Concluidos = QStringLiteral("Structura/40-49 Arquivo/41 Concluídos");
const QString Entrada = QStringLiteral("Structura/00-09 Sistema/01 Entrada");
constexpr int KioTimeout = 15000;

// Responde ao próximo diálogo modal (a prévia de lote ou "Ver o erro").
class DialogAnswer : public QObject
{
public:
    using Inspect = std::function<void(QMessageBox *)>;

    DialogAnswer(QMessageBox::StandardButton button, Inspect inspect = {})
        : m_button(button)
        , m_inspect(std::move(inspect))
    {
        m_timer.setInterval(20);
        connect(&m_timer, &QTimer::timeout, this, [this] {
            auto *box = qobject_cast<QMessageBox *>(QApplication::activeModalWidget());
            if (!box) {
                return;
            }
            m_timer.stop();
            seen = true;
            text = box->text();
            informative = box->informativeText();
            plainText = box->textFormat() == Qt::PlainText;
            defaultIsCancel = static_cast<QAbstractButton *>(box->defaultButton()) == box->button(QMessageBox::Cancel);
            if (m_inspect) {
                m_inspect(box);
            }
            box->button(m_button)->click();
        });
        m_timer.start();
    }

    bool seen = false;
    bool plainText = false;
    bool defaultIsCancel = false;
    QString text;
    QString informative;

private:
    QMessageBox::StandardButton m_button;
    Inspect m_inspect;
    QTimer m_timer;
};
// Mede o maior intervalo em que o laço de eventos da interface ficou parado.
// Um timer de 20 ms que deixa de disparar por X ms = interface congelada por X ms.
class UiFreezeMeter
{
public:
    UiFreezeMeter()
    {
        m_clock.start();
        m_timer.setInterval(20);
        QObject::connect(&m_timer, &QTimer::timeout, [this] {
            tick();
        });
        m_timer.start();
    }

    // Processa eventos por um instante para registrar o último intervalo.
    qint64 maxGapMs()
    {
        QTest::qWait(100);
        tick();
        return m_maxGap;
    }

private:
    void tick()
    {
        const qint64 now = m_clock.elapsed();
        m_maxGap = qMax(m_maxGap, now - m_last);
        m_last = now;
    }

    QElapsedTimer m_clock;
    QTimer m_timer;
    qint64 m_last = 0;
    qint64 m_maxGap = 0;
};

// Acima disto o atraso é perceptível para quem clicou no menu.
constexpr qint64 PerceptibleMs = 250;
} // namespace

class StructuraIntegration : public QObject
{
    Q_OBJECT

private:
    std::unique_ptr<QTemporaryDir> m_home;
    KAbstractFileItemActionPlugin *m_action = nullptr;
    KOverlayIconPlugin *m_overlay = nullptr;
    std::unique_ptr<QSignalSpy> m_errors;
    QWidget m_window;

    QString home(const QString &rel = {}) const
    {
        return rel.isEmpty() ? m_home->path() : m_home->path() + QLatin1Char('/') + rel;
    }

    QString configFile() const
    {
        return home(QStringLiteral(".config/structura/config.toml"));
    }

    void touch(const QString &rel)
    {
        QFile f(home(rel));
        QVERIFY2(f.open(QIODevice::WriteOnly), qPrintable(f.fileName()));
        f.write("x");
    }

    void writeConfig(const QByteArray &toml)
    {
        QDir().mkpath(QFileInfo(configFile()).absolutePath());
        QFile f(configFile());
        QVERIFY(f.open(QIODevice::WriteOnly | QIODevice::Truncate));
        f.write(toml);
    }

    QStringList ls(const QString &rel) const
    {
        return QDir(home(rel)).entryList(QDir::NoDotAndDotDot | QDir::AllEntries, QDir::Name);
    }

    QString history() const
    {
        QFile f(home(QStringLiteral("Structura/.structura/historico.log")));
        return f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()) : QString();
    }

    QMenu *menuFor(const QStringList &rels)
    {
        KFileItemList items;
        for (const QString &rel : rels) {
            items << KFileItem(QUrl::fromLocalFile(rel.startsWith(QLatin1Char('/')) ? rel : home(rel)));
        }
        const QList<QAction *> actions = m_action->actions(KFileItemListProperties(items), &m_window);
        if (actions.size() != 1 || !actions.first()->menu()) {
            return nullptr;
        }
        return actions.first()->menu();
    }

    static QAction *find(QMenu *menu, const QString &text)
    {
        if (!menu) {
            return nullptr;
        }
        for (QAction *a : menu->actions()) {
            if (a->text() == text) {
                return a;
            }
            if (QAction *sub = find(a->menu(), text)) {
                return sub;
            }
        }
        return nullptr;
    }

    // Texto de todas as entradas do menu, para mensagens de falha legíveis.
    static QStringList texts(QMenu *menu)
    {
        QStringList out;
        if (menu) {
            for (QAction *a : menu->actions()) {
                if (!a->isSeparator()) {
                    out << a->text();
                }
            }
        }
        return out;
    }

    void trigger(const QStringList &rels, const QString &text)
    {
        QMenu *menu = menuFor(rels);
        QAction *a = find(menu, text);
        QVERIFY2(a, qPrintable(QStringLiteral("\"%1\" não está no menu: %2").arg(text, texts(menu).join(QStringLiteral(" | ")))));
        QVERIFY2(a->isEnabled(), qPrintable(text));
        a->trigger();
    }

    void createStructure()
    {
        trigger({QString()}, QStringLiteral("Criar estrutura PARA + Johnny.Decimal"));
        QVERIFY(QFileInfo(home(Ativos)).isDir());
    }

    QStringList overlays(const QString &rel) const
    {
        return m_overlay->getOverlays(QUrl::fromLocalFile(home(rel)));
    }

private Q_SLOTS:
    void initTestCase()
    {
        const KPluginMetaData meta(QStringLiteral(STRUCTURA_ACTION_PLUGIN));
        QVERIFY2(meta.isValid(), STRUCTURA_ACTION_PLUGIN);
        QCOMPARE(meta.name(), QStringLiteral("Structura"));
        QVERIFY(meta.mimeTypes().contains(QStringLiteral("all/all")));
        auto result = KPluginFactory::instantiatePlugin<KAbstractFileItemActionPlugin>(meta, this);
        QVERIFY2(result, qPrintable(result.errorString));
        m_action = result.plugin;
        m_errors = std::make_unique<QSignalSpy>(m_action, &KAbstractFileItemActionPlugin::error);

        // O Dolphin carrega overlays com QPluginLoader + qobject_cast, como aqui.
        QPluginLoader loader(QStringLiteral(STRUCTURA_OVERLAY_PLUGIN));
        m_overlay = qobject_cast<KOverlayIconPlugin *>(loader.instance());
        QVERIFY2(m_overlay, qPrintable(loader.errorString()));
    }

    void init()
    {
        // HOME novo por teste; XDG_CONFIG_HOME vazio faz a config ir para $HOME/.config.
        m_home = std::make_unique<QTemporaryDir>();
        QVERIFY(m_home->isValid());
        qputenv("HOME", QFile::encodeName(m_home->path()));
        qunsetenv("XDG_CONFIG_HOME");
        m_errors->clear();
    }

    void cleanup()
    {
        // Não deixar jobs de um teste terminarem no HOME do seguinte.
        QTest::qWait(50);
    }

    // ---- Carregamento e menu ------------------------------------------------

    void menuOffersOnlyCreationBeforeInit()
    {
        touch(QStringLiteral("a.pdf"));
        QMenu *menu = menuFor({QStringLiteral("a.pdf")});
        QVERIFY(menu);
        QCOMPARE(texts(menu), QStringList{QStringLiteral("Criar estrutura PARA + Johnny.Decimal")});
    }

    void createStructureWritesTreeAndConfig()
    {
        createStructure();
        QVERIFY(QFileInfo(home(Entrada)).isDir());
        QVERIFY(QFileInfo(home(Concluidos)).isDir());
        QVERIFY(QFileInfo::exists(configFile()));
        QVERIFY(m_errors->isEmpty());
    }

    void readyMenuListsActionsAndDestinations()
    {
        createStructure();
        touch(QStringLiteral("a.pdf"));
        QMenu *menu = menuFor({QStringLiteral("a.pdf")});
        const QStringList top = texts(menu);
        QCOMPARE(top.mid(0, 3), (QStringList{QStringLiteral("Mover para a Entrada"), QStringLiteral("Arquivar em"), QStringLiteral("Atribuir ID Johnny.Decimal")}));
        QVERIFY(top.contains(QStringLiteral("Abrir espaço de trabalho")));
        QVERIFY(top.contains(QStringLiteral("Configurar Structura…")));
        QVERIFY(find(menu, QStringLiteral("11 Ativos")));
        QVERIFY(find(menu, QStringLiteral("41 Concluídos")));
        // fora de uma categoria não há o que numerar
        QVERIFY(!find(menu, QStringLiteral("Atribuir ID Johnny.Decimal"))->isEnabled());
    }

    void remoteUrlsGetNoMenu()
    {
        KFileItemList items{KFileItem(QUrl(QStringLiteral("sftp://servidor/pasta/a.pdf")))};
        QVERIFY(m_action->actions(KFileItemListProperties(items), &m_window).isEmpty());
    }

    // ---- KIO, IDs e desfazer ------------------------------------------------

    void fileIntoMovesWithKioAndRegistersId()
    {
        createStructure();
        touch(QStringLiteral("Proposta.pdf"));
        UiFreezeMeter meter;
        trigger({QStringLiteral("Proposta.pdf")}, QStringLiteral("11 Ativos"));
        // sem contenção, a confirmação (trava + revalidação + registro) não congela a interface
        const qint64 gap = meter.maxGapMs();
        QVERIFY2(gap < PerceptibleMs, qPrintable(QStringLiteral("interface parada por %1 ms").arg(gap)));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.01 Proposta.pdf"))), KioTimeout);
        QVERIFY(!QFile::exists(home(QStringLiteral("Proposta.pdf"))));
        QVERIFY(history().contains(QStringLiteral("emitido\t11.01\t11.01 Proposta.pdf")));
        QVERIFY(m_errors->isEmpty());
    }

    void toInboxStripsIdAndShowsEmblem()
    {
        createStructure();
        touch(Ativos + QStringLiteral("/11.01 Rascunho.pdf"));
        trigger({Ativos + QStringLiteral("/11.01 Rascunho.pdf")}, QStringLiteral("Mover para a Entrada"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Entrada + QStringLiteral("/Rascunho.pdf"))), KioTimeout);
        QCOMPARE(overlays(Entrada + QStringLiteral("/Rascunho.pdf")), QStringList{QStringLiteral("emblem-important")});
    }

    void assignIdNumbersLooseItemInPlace()
    {
        createStructure();
        touch(Ativos + QStringLiteral("/Solto.pdf"));
        QCOMPARE(overlays(Ativos + QStringLiteral("/Solto.pdf")), QStringList{QStringLiteral("emblem-warning")});
        trigger({Ativos + QStringLiteral("/Solto.pdf")}, QStringLiteral("Atribuir ID Johnny.Decimal"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.01 Solto.pdf"))), KioTimeout);
        QVERIFY(overlays(Ativos + QStringLiteral("/11.01 Solto.pdf")).isEmpty());
    }

    void undoRestoresFileAndIdStaysBurned()
    {
        createStructure();
        touch(QStringLiteral("A.pdf"));
        auto *undo = KIO::FileUndoManager::self();
        trigger({QStringLiteral("A.pdf")}, QStringLiteral("11 Ativos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.01 A.pdf"))), KioTimeout);
        QTRY_VERIFY_WITH_TIMEOUT(undo->isUndoAvailable(), KioTimeout);
        undo->undo();
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(QStringLiteral("A.pdf"))), KioTimeout);
        QVERIFY(!QFile::exists(home(Ativos + QStringLiteral("/11.01 A.pdf"))));
        // contrato de IDs: 11.01 foi emitido e não volta
        trigger({QStringLiteral("A.pdf")}, QStringLiteral("11 Ativos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.02 A.pdf"))), KioTimeout);
    }

    // ---- Prévia: confirmar e cancelar ---------------------------------------

    void batchPreviewConfirmMovesEverything()
    {
        createStructure();
        touch(QStringLiteral("x.pdf"));
        touch(QStringLiteral("y.pdf"));
        DialogAnswer answer(QMessageBox::Ok);
        trigger({QStringLiteral("x.pdf"), QStringLiteral("y.pdf")}, QStringLiteral("11 Ativos"));
        QVERIFY(answer.seen);
        QVERIFY(answer.plainText);
        QVERIFY(answer.defaultIsCancel);
        QCOMPARE(answer.text, QStringLiteral("2 itens serão movidos ou renomeados:"));
        QVERIFY(answer.informative.contains(QStringLiteral("x.pdf  →  11 Ativos/11.01 x.pdf")));
        QTRY_COMPARE_WITH_TIMEOUT(ls(Ativos), (QStringList{QStringLiteral("11.01 x.pdf"), QStringLiteral("11.02 y.pdf")}), KioTimeout);
    }

    void batchPreviewCancelMovesNothingAndBurnsNoId()
    {
        createStructure();
        touch(QStringLiteral("x.pdf"));
        touch(QStringLiteral("y.pdf"));
        DialogAnswer answer(QMessageBox::Cancel);
        trigger({QStringLiteral("x.pdf"), QStringLiteral("y.pdf")}, QStringLiteral("11 Ativos"));
        QVERIFY(answer.seen);
        QTest::qWait(300);
        QVERIFY(ls(Ativos).isEmpty());
        QVERIFY(QFile::exists(home(QStringLiteral("x.pdf"))));
        QVERIFY(history().isEmpty());
        // nada foi confirmado, então 11.01 continua disponível
        trigger({QStringLiteral("x.pdf")}, QStringLiteral("11 Ativos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.01 x.pdf"))), KioTimeout);
    }

    // ---- A01: proteção estrutural -------------------------------------------

    void a01_structuralFoldersAreProtected()
    {
        createStructure();
        for (const QString &rel : {QStringLiteral("Structura"), QStringLiteral("Structura/10-19 Projetos"), Ativos, Entrada, QStringLiteral("Structura/.structura")}) {
            QDir().mkpath(home(rel));
            QMenu *menu = menuFor({rel});
            QVERIFY2(find(menu, QStringLiteral("Pasta da estrutura: protegida")), qPrintable(rel));
            QVERIFY2(!find(menu, QStringLiteral("Arquivar em")), qPrintable(rel));
        }
    }

    void a01_symlinkAndAncestorCannotBypass()
    {
        createStructure();
        QVERIFY(QFile::link(home(QStringLiteral("Structura")), home(QStringLiteral("atalho"))));
        const QString viaLink = QStringLiteral("atalho/10-19 Projetos/11 Ativos");
        QVERIFY(QFileInfo(home(viaLink)).isDir());
        QVERIFY(find(menuFor({viaLink}), QStringLiteral("Pasta da estrutura: protegida")));
        // a pasta que contém a raiz (a própria home)
        QVERIFY(find(menuFor({home()}), QStringLiteral("Pasta da estrutura: protegida")));
        // destino pelo atalho continua valendo para itens comuns
        touch(QStringLiteral("a.pdf"));
        trigger({QStringLiteral("a.pdf")}, QStringLiteral("11 Ativos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.01 a.pdf"))), KioTimeout);
    }

    // ---- Parecer Codex: B01, B02 ---------------------------------------------

    void b01_internalFilesAreProtected()
    {
        createStructure();
        touch(QStringLiteral("a.pdf"));
        trigger({QStringLiteral("a.pdf")}, QStringLiteral("11 Ativos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.01 a.pdf"))), KioTimeout);
        for (const QString &f : {QStringLiteral("registro.toml"), QStringLiteral("historico.log"), QStringLiteral("trava")}) {
            const QString rel = QStringLiteral("Structura/.structura/") + f;
            QVERIFY2(QFile::exists(home(rel)), qPrintable(rel));
            QMenu *menu = menuFor({rel});
            QVERIFY2(find(menu, QStringLiteral("Pasta da estrutura: protegida")), qPrintable(rel));
            QVERIFY2(!find(menu, QStringLiteral("Arquivar em")), qPrintable(rel));
        }
    }

    void b02_categoryLinkedOutsideIsRefused()
    {
        createStructure();
        QDir().mkpath(home(QStringLiteral("fora")));
        QVERIFY(QDir(home(Concluidos)).removeRecursively());
        QVERIFY(QFile::link(home(QStringLiteral("fora")), home(Concluidos)));
        touch(QStringLiteral("a.pdf"));
        trigger({QStringLiteral("a.pdf")}, QStringLiteral("41 Concluídos"));
        QCOMPARE(m_errors->count(), 1);
        QVERIFY(m_errors->first().first().toString().contains(QStringLiteral("fora do espaço de trabalho")));
        QTest::qWait(300);
        QVERIFY(QFile::exists(home(QStringLiteral("a.pdf"))));
        QVERIFY(ls(QStringLiteral("fora")).isEmpty());
    }

    // ---- A02: IDs preservados nunca reutilizados ----------------------------

    void a02_preservedIdIsNeverReissued()
    {
        writeConfig("renumber_on_move = false\n");
        createStructure();
        touch(QStringLiteral("Memorial.pdf"));
        trigger({QStringLiteral("Memorial.pdf")}, QStringLiteral("11 Ativos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.01 Memorial.pdf"))), KioTimeout);

        trigger({Ativos + QStringLiteral("/11.01 Memorial.pdf")}, QStringLiteral("41 Concluídos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Concluidos + QStringLiteral("/11.01 Memorial.pdf"))), KioTimeout);
        QVERIFY(overlays(Concluidos + QStringLiteral("/11.01 Memorial.pdf")).isEmpty());

        touch(QStringLiteral("Proposta.pdf"));
        trigger({QStringLiteral("Proposta.pdf")}, QStringLiteral("11 Ativos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.02 Proposta.pdf"))), KioTimeout);
    }

    void a02_duplicateIdsAreWarnedInMenu()
    {
        createStructure();
        touch(Ativos + QStringLiteral("/11.07 A.pdf"));
        touch(Concluidos + QStringLiteral("/11.07 B.pdf"));
        touch(QStringLiteral("c.pdf"));
        QMenu *menu = menuFor({QStringLiteral("c.pdf")});
        QAction *warn = find(menu, QStringLiteral("IDs duplicados: 11.07 (2×)"));
        QVERIFY2(warn, qPrintable(texts(menu).join(QStringLiteral(" | "))));
        QVERIFY(!warn->isEnabled());
    }

    // ---- A03: confirmação transacional --------------------------------------

    void a03_stalePreviewIsRejectedAndNothingMoves()
    {
        createStructure();
        touch(QStringLiteral("x.pdf"));
        touch(QStringLiteral("y.pdf"));
        // enquanto a prévia está aberta, outro processo cria 11.01
        DialogAnswer answer(QMessageBox::Ok, [this](QMessageBox *) {
            touch(Ativos + QStringLiteral("/11.01 Outro.pdf"));
        });
        trigger({QStringLiteral("x.pdf"), QStringLiteral("y.pdf")}, QStringLiteral("11 Ativos"));
        QVERIFY(answer.seen);
        QCOMPARE(m_errors->count(), 1);
        QVERIFY(m_errors->first().first().toString().contains(QStringLiteral("Nada foi movido")));
        QTest::qWait(300);
        QCOMPARE(ls(Ativos), QStringList{QStringLiteral("11.01 Outro.pdf")});
        QVERIFY(QFile::exists(home(QStringLiteral("x.pdf"))));
    }

    void a03_busyLockRefusesWithoutMovingAnything()
    {
        createStructure();
        touch(QStringLiteral("a.pdf"));
        QDir().mkpath(home(QStringLiteral("Structura/.structura")));
        const int fd = ::open(QFile::encodeName(home(QStringLiteral("Structura/.structura/trava"))).constData(), O_CREAT | O_RDWR, 0644);
        QVERIFY(fd >= 0);
        QCOMPARE(::flock(fd, LOCK_EX), 0);
        UiFreezeMeter meter;
        trigger({QStringLiteral("a.pdf")}, QStringLiteral("11 Ativos"));
        const qint64 gap = meter.maxGapMs();
        ::close(fd);

        // garantias transacionais: recusa explícita, nada movido, nenhum ID emitido
        QCOMPARE(m_errors->count(), 1);
        QVERIFY(m_errors->first().first().toString().contains(QStringLiteral("em andamento")));
        QVERIFY(QFile::exists(home(QStringLiteral("a.pdf"))));
        QVERIFY(ls(Ativos).isEmpty());
        QVERIFY(history().isEmpty());

        // Responsividade sob contenção (AGENTS.md): a trava é tentada uma vez, sem espera.
        qInfo("interface parada por %lld ms com a trava ocupada", static_cast<long long>(gap));
        QVERIFY2(gap < PerceptibleMs, qPrintable(QStringLiteral("interface parada por %1 ms").arg(gap)));

        // nenhum ID consumido: liberada a trava, a mesma operação recebe 11.01
        m_errors->clear();
        trigger({QStringLiteral("a.pdf")}, QStringLiteral("11 Ativos"));
        QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(home(Ativos + QStringLiteral("/11.01 a.pdf"))), KioTimeout);
        QVERIFY(m_errors->isEmpty());
    }

    // ---- A04: configuração e destino ----------------------------------------

    void a04_invalidConfigIsReportedNotCrashed()
    {
        writeConfig("root = \"/usr\"\n");
        touch(QStringLiteral("a.pdf"));
        QMenu *menu = menuFor({QStringLiteral("a.pdf")});
        QVERIFY(find(menu, QStringLiteral("Configuração inválida")));
        QVERIFY(!find(menu, QStringLiteral("Criar estrutura PARA + Johnny.Decimal")));

        DialogAnswer answer(QMessageBox::Ok);
        find(menu, QStringLiteral("Ver o erro"))->trigger();
        QVERIFY(answer.seen);
        QVERIFY(answer.plainText);
        QVERIFY(answer.text.contains(QStringLiteral("pasta do sistema")));

        // antes da v0.1.1, esta ação derrubava o processo
        find(menu, QStringLiteral("Abrir espaço de trabalho"))->trigger();
        QCOMPARE(m_errors->count(), 1);
    }

    void a04_incompleteStructureIsCompleted()
    {
        createStructure();
        QFile f(configFile());
        QVERIFY(f.open(QIODevice::ReadOnly));
        QByteArray body = f.readAll();
        f.close();
        const QByteArray anchor = "name = \"Em espera\"";
        QVERIFY(body.contains(anchor));
        body.replace(anchor, QByteArray(anchor + "\n\n[[areas.categories]]\nid = 13\nname = \"Propostas\""));
        writeConfig(body);

        touch(QStringLiteral("a.pdf"));
        trigger({QStringLiteral("a.pdf")}, QStringLiteral("Completar estrutura (1 pasta(s) faltando)"));
        QVERIFY(QFileInfo(home(QStringLiteral("Structura/10-19 Projetos/13 Propostas"))).isDir());
        QVERIFY(!find(menuFor({QStringLiteral("a.pdf")}), QStringLiteral("Completar estrutura (1 pasta(s) faltando)")));
    }

    void a04_destinationRemovedAfterMenuIsRejected()
    {
        createStructure();
        touch(QStringLiteral("a.pdf"));
        QMenu *menu = menuFor({QStringLiteral("a.pdf")});
        QAction *dest = find(menu, QStringLiteral("41 Concluídos"));
        QVERIFY(dest);
        // a configuração muda depois de o menu ser montado: a área 4 deixa de existir
        writeConfig("[[areas]]\nrange = 0\nname = \"Sistema\"\ncategories = [{ id = 1, name = \"Entrada\" }]\n");
        dest->trigger();
        QCOMPARE(m_errors->count(), 1);
        QVERIFY(m_errors->first().first().toString().contains(QStringLiteral("configuração atual")));
        QTest::qWait(300);
        QVERIFY(QFile::exists(home(QStringLiteral("a.pdf"))));
    }
};

QTEST_MAIN(StructuraIntegration)

#include "structura_integration.moc"
