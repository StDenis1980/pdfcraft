//! Tinta Office: how the update check looks for our releases. craft-update's own check asks
//! getartcraft.com first, a server of another project, and offers a finished version only releases
//! that GitHub doesn't mark as pre-releases, while every Tinta preview is marked so: it never found
//! one. A rebranded build asks GitHub for its own releases only, previews included, and Download
//! opens the download page on tintaoffice.com. Nothing about the person is sent, not even the
//! version. The upstream build keeps craft-update's check.

#[cfg(not(target_arch = "wasm32"))]
use craft::update::{
    CheckError, Release,
    http::Fetched,
    release::parse_github_release_list,
    stack_dialogs::{UpdateCheckDialog, UpdatePromptDialog},
    updater::{CheckContext, Updater},
    version::{offers_update, parse},
};

/// `updater` with this module's check in a rebranded build.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn with_check(updater: Updater) -> Updater {
    if pdfcraft_engine::brand::REBRANDED { updater.with_check(std::sync::Arc::new(check)) } else { updater }
}

/// Turns the updater's prompt into a notice with Download and Later. craft-update offers Update and
/// Restart to every standalone Linux copy without looking at the release's files, but our builds aren't
/// signed yet and carry other names than it installs, so a rebranded build never replaces itself.
/// `done` says that the prompt on `host` was turned already. Call it after [`Updater::run`].
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn download_only(host: &mut craft::ui::dialog::DialogHost, updater: &Updater, app: &'static craft::update::App, done: &mut bool) {
    if !pdfcraft_engine::brand::REBRANDED || !updater.prompt_open() {
        *done = false;
        return;
    }
    if let Some(prompt) = host.get_mut::<UpdatePromptDialog>()
        && !std::mem::replace(done, true)
    {
        *prompt = UpdatePromptDialog::new(prompt.release().clone(), pdfcraft_engine::build_info::version(), false);
        prompt.set_app(app);
    }
}

/// The result dialog of a check. A rebranded build never installs a release itself ([`download_only`]).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn check_dialog() -> UpdateCheckDialog {
    let dialog = UpdateCheckDialog::new(env!("CARGO_PKG_VERSION"));
    if pdfcraft_engine::brand::REBRANDED { dialog.with_self_updating(false) } else { dialog }
}

/// Where a chosen Download leads: `release` upstream, the site's page in `lang` in a rebranded build.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn download_url(release: String, lang: &str) -> String {
    if pdfcraft_engine::brand::REBRANDED { download_page(lang).to_owned() } else { release }
}

#[cfg(not(target_arch = "wasm32"))]
fn check(cx: &CheckContext) -> Result<Option<Release>, CheckError> {
    let repo = cx.app.repo;
    match cx.http()?.get_api(&format!("https://api.github.com/repos/{repo}/releases?per_page=10"), None)? {
        Fetched::Body { text, .. } => Ok(newer(&text, repo, &cx.version)?),
        Fetched::RateLimited { .. } => Err(CheckError::RateLimited),
        Fetched::NotFound => Err(CheckError::Failed(format!("GitHub has no repository {repo}"))),
        Fetched::NotModified => Ok(None),
    }
}

/// The newest release in GitHub's list `json`, previews included, when it is newer than `running`.
#[cfg(not(target_arch = "wasm32"))]
fn newer(json: &str, repo: &str, running: &str) -> Result<Option<Release>, String> {
    let latest = parse_github_release_list(json, repo, true)?;
    Ok(latest.filter(|release| release.version.as_ref().zip(parse(running)).is_some_and(|(latest, running)| offers_update(latest, &running))))
}

/// Each language's download page on tintaoffice.com (the site's `pages.py`); any other language
/// gets the English one.
const PAGES: &[(&str, &str)] = &[
    ("es", "https://tintaoffice.com/descargar/"),
    ("uk", "https://tintaoffice.com/uk/zavantazhyty/"),
    ("ca", "https://tintaoffice.com/ca/descarrega/"),
    ("ca-valencia", "https://tintaoffice.com/va/descarrega/"),
    ("gl", "https://tintaoffice.com/gl/descargar/"),
    ("eu", "https://tintaoffice.com/eu/deskargatu/"),
    ("fr", "https://tintaoffice.com/fr/telecharger/"),
    ("it", "https://tintaoffice.com/it/scarica/"),
    ("de", "https://tintaoffice.com/de/herunterladen/"),
    ("pl", "https://tintaoffice.com/pl/pobierz/"),
    ("ro", "https://tintaoffice.com/ro/descarca/"),
    ("cs", "https://tintaoffice.com/cs/stahnout/"),
    ("lt", "https://tintaoffice.com/lt/atsisiusti/"),
    ("pt", "https://tintaoffice.com/pt/transferir/"),
    ("pt-br", "https://tintaoffice.com/pt-br/baixar/"),
];

/// The entry for the language `lang` (`es`, `ca-valencia`, `pt_BR`…), else for its first part.
fn find<T: Copy>(table: &[(&str, T)], lang: &str) -> Option<T> {
    let full = lang.replace('_', "-").to_ascii_lowercase();
    let short = full.split('-').next().unwrap_or_default();
    let entry = |code: &str| table.iter().find(|(c, _)| *c == code).map(|(_, value)| *value);
    entry(&full).or_else(|| entry(short))
}

/// Where Download leads: the download page in the interface language `lang`.
pub fn download_page(lang: &str) -> &'static str {
    find(PAGES, lang).unwrap_or("https://tintaoffice.com/en/download/")
}

/// The words of craft-update's dialogs, which the shared catalogues have in few languages.
const DIALOG: [&str; 16] = [
    "Update available",
    "Update",
    "{app} {version} is available with the latest features and bug fixes.",
    "What's New",
    "All releases are listed at",
    "by {developer}",
    "Check for Updates",
    "Checking for updates…",
    "{app} {running} is the newest version.",
    "The update check failed.",
    "Check Again",
    "Cannot auto-update this installation type. Please download manually.",
    "GitHub's request limit was reached. Try again later.",
    "Check Now",
    "Updates have not been checked yet.",
    "Release Notes",
];

/// `embedded` with a row for each of the update dialogs' words that a language lacks, so the dialogs speak the
/// interface language. A row the catalogues have wins.
pub fn with_words(embedded: &'static craft_i18n::Embedded) -> &'static craft_i18n::Embedded {
    let row = |catalog: &str, word: &str| {
        catalog.lines().any(|line| line.strip_prefix('\t').and_then(|l| l.strip_prefix(word)).is_some_and(|l| l.starts_with('\t')))
    };
    let with = |&(code, shared, app): &(&'static str, &'static str, &'static str)| {
        let words = find(DIALOG_WORDS, code)?;
        let mut added = String::new();
        for (source, translation) in DIALOG.iter().zip(words) {
            if !row(shared, source) && !row(app, source) {
                added.push_str(&format!("\t{source}\t{translation}\n"));
            }
        }
        if added.is_empty() {
            return None;
        }
        let app: &'static str = Box::leak(format!("{}\n{added}", app.trim_end_matches('\n')).into_boxed_str());
        Some((code, shared, app))
    };
    Box::leak(embedded.iter().map(|entry| with(entry).unwrap_or(*entry)).collect())
}

const DIALOG_WORDS: &[(&str, [&str; 16])] = &[
    (
        "es",
        [
            "Actualización disponible",
            "Actualización",
            "{app} {version} está disponible con las últimas funciones y correcciones.",
            "Novedades",
            "Todas las versiones están en",
            "de {developer}",
            "Buscar actualizaciones",
            "Buscando actualizaciones…",
            "{app} {running} es la versión más reciente.",
            "No se pudo comprobar si hay actualizaciones.",
            "Comprobar de nuevo",
            "Esta instalación no se actualiza sola. Descargue la versión nueva desde el sitio web.",
            "Se alcanzó el límite de consultas de GitHub. Inténtelo más tarde.",
            "Comprobar ahora",
            "Todavía no se han buscado actualizaciones.",
            "Notas de la versión",
        ],
    ),
    (
        "ca",
        [
            "Actualització disponible",
            "Actualització",
            "{app} {version} està disponible amb les últimes funcions i correccions.",
            "Novetats",
            "Totes les versions són a",
            "de {developer}",
            "Cerca actualitzacions",
            "S'estan cercant actualitzacions…",
            "{app} {running} és la versió més recent.",
            "No s'ha pogut comprovar si hi ha actualitzacions.",
            "Torna a comprovar",
            "Aquesta instal·lació no s'actualitza sola. Baixeu la versió nova del lloc web.",
            "S'ha arribat al límit de consultes de GitHub. Torneu-ho a provar més tard.",
            "Comprova-ho ara",
            "Encara no s'han cercat actualitzacions.",
            "Notes de la versió",
        ],
    ),
    (
        "gl",
        [
            "Actualización dispoñible",
            "Actualización",
            "{app} {version} está dispoñible coas últimas funcións e correccións.",
            "Novidades",
            "Todas as versións están en",
            "de {developer}",
            "Buscar actualizacións",
            "Buscando actualizacións…",
            "{app} {running} é a versión máis recente.",
            "Non se puido comprobar se hai actualizacións.",
            "Comprobar de novo",
            "Esta instalación non se actualiza soa. Descargue a versión nova desde o sitio web.",
            "Alcanzouse o límite de consultas de GitHub. Ténteo máis tarde.",
            "Comprobar agora",
            "Aínda non se buscaron actualizacións.",
            "Notas da versión",
        ],
    ),
    (
        "eu",
        [
            "Eguneraketa eskuragarri",
            "Eguneraketa",
            "{app} {version} eskuragarri dago, azken funtzio eta zuzenketekin.",
            "Berritasunak",
            "Bertsio guztiak hemen daude:",
            "Egilea: {developer}",
            "Bilatu eguneraketak",
            "Eguneraketak bilatzen…",
            "{app} {running} da bertsio berriena.",
            "Ezin izan da eguneraketarik dagoen egiaztatu.",
            "Egiaztatu berriro",
            "Instalazio hau ez da bere kabuz eguneratzen. Deskargatu bertsio berria webgunetik.",
            "GitHub-en eskaera-muga gainditu da. Saiatu geroago.",
            "Egiaztatu orain",
            "Oraindik ez da eguneraketarik bilatu.",
            "Bertsio-oharrak",
        ],
    ),
    (
        "uk",
        [
            "Доступне оновлення",
            "Оновлення",
            "Доступна {app} {version} з новими можливостями та виправленнями.",
            "Що нового",
            "Усі версії перелічено на",
            "від {developer}",
            "Перевірити оновлення",
            "Перевіряю оновлення…",
            "{app} {running} — найновіша версія.",
            "Не вдалося перевірити оновлення.",
            "Перевірити ще раз",
            "Ця копія не оновлюється сама. Завантажте нову версію із сайту.",
            "Вичерпано ліміт запитів до GitHub. Спробуйте пізніше.",
            "Перевірити зараз",
            "Оновлення ще не перевірялися.",
            "Примітки до версії",
        ],
    ),
    (
        "fr",
        [
            "Mise à jour disponible",
            "Mise à jour",
            "{app} {version} est disponible avec les dernières fonctions et corrections.",
            "Nouveautés",
            "Toutes les versions sont sur",
            "par {developer}",
            "Rechercher des mises à jour",
            "Recherche de mises à jour…",
            "{app} {running} est la version la plus récente.",
            "La recherche de mises à jour a échoué.",
            "Vérifier à nouveau",
            "Cette installation ne se met pas à jour seule. Téléchargez la nouvelle version depuis le site web.",
            "La limite de requêtes de GitHub est atteinte. Réessayez plus tard.",
            "Vérifier maintenant",
            "Les mises à jour n'ont pas encore été recherchées.",
            "Notes de version",
        ],
    ),
    (
        "it",
        [
            "Aggiornamento disponibile",
            "Aggiornamento",
            "{app} {version} è disponibile con le ultime funzioni e correzioni.",
            "Novità",
            "Tutte le versioni sono su",
            "di {developer}",
            "Cerca aggiornamenti",
            "Ricerca di aggiornamenti…",
            "{app} {running} è la versione più recente.",
            "La ricerca di aggiornamenti non è riuscita.",
            "Controlla di nuovo",
            "Questa installazione non si aggiorna da sola. Scarichi la nuova versione dal sito web.",
            "È stato raggiunto il limite di richieste di GitHub. Riprovi più tardi.",
            "Controlla ora",
            "Gli aggiornamenti non sono ancora stati cercati.",
            "Note sulla versione",
        ],
    ),
    (
        "de",
        [
            "Aktualisierung verfügbar",
            "Aktualisierung",
            "{app} {version} ist mit den neuesten Funktionen und Fehlerbehebungen verfügbar.",
            "Neuigkeiten",
            "Alle Versionen finden Sie unter",
            "von {developer}",
            "Nach Aktualisierungen suchen",
            "Suche nach Aktualisierungen…",
            "{app} {running} ist die neueste Version.",
            "Die Suche nach Aktualisierungen ist fehlgeschlagen.",
            "Erneut prüfen",
            "Diese Installation aktualisiert sich nicht selbst. Laden Sie die neue Version von der Website herunter.",
            "Das Anfragelimit von GitHub ist erreicht. Versuchen Sie es später erneut.",
            "Jetzt prüfen",
            "Es wurde noch nicht nach Aktualisierungen gesucht.",
            "Versionshinweise",
        ],
    ),
    (
        "pl",
        [
            "Dostępna aktualizacja",
            "Aktualizacja",
            "Dostępna jest wersja {app} {version} z najnowszymi funkcjami i poprawkami.",
            "Co nowego",
            "Wszystkie wersje są na stronie",
            "autor: {developer}",
            "Sprawdź aktualizacje",
            "Sprawdzanie aktualizacji…",
            "{app} {running} to najnowsza wersja.",
            "Nie udało się sprawdzić aktualizacji.",
            "Sprawdź ponownie",
            "Ta instalacja nie aktualizuje się sama. Pobierz nową wersję ze strony internetowej.",
            "Osiągnięto limit zapytań GitHub. Spróbuj ponownie później.",
            "Sprawdź teraz",
            "Nie sprawdzano jeszcze aktualizacji.",
            "Informacje o wersji",
        ],
    ),
    (
        "ro",
        [
            "Actualizare disponibilă",
            "Actualizare",
            "{app} {version} este disponibil, cu cele mai noi funcții și corecții.",
            "Noutăți",
            "Toate versiunile sunt la",
            "de {developer}",
            "Caută actualizări",
            "Se caută actualizări…",
            "{app} {running} este cea mai nouă versiune.",
            "Căutarea actualizărilor a eșuat.",
            "Verifică din nou",
            "Această instalare nu se actualizează singură. Descărcați versiunea nouă de pe site.",
            "S-a atins limita de cereri GitHub. Încercați din nou mai târziu.",
            "Verifică acum",
            "Actualizările nu au fost căutate încă.",
            "Note de lansare",
        ],
    ),
    (
        "cs",
        [
            "Je k dispozici aktualizace",
            "Aktualizace",
            "{app} {version} je k dispozici s nejnovějšími funkcemi a opravami.",
            "Co je nového",
            "Všechny verze najdete na",
            "autor: {developer}",
            "Vyhledat aktualizace",
            "Vyhledávají se aktualizace…",
            "{app} {running} je nejnovější verze.",
            "Vyhledání aktualizací se nezdařilo.",
            "Zkontrolovat znovu",
            "Tato instalace se neaktualizuje sama. Stáhněte si novou verzi z webu.",
            "Byl dosažen limit požadavků GitHubu. Zkuste to později.",
            "Zkontrolovat nyní",
            "Aktualizace se ještě nevyhledávaly.",
            "Poznámky k verzi",
        ],
    ),
    (
        "lt",
        [
            "Yra naujinimas",
            "Naujinimas",
            "Yra {app} {version} su naujausiomis funkcijomis ir pataisymais.",
            "Kas naujo",
            "Visos versijos išvardytos",
            "kūrėjas: {developer}",
            "Ieškoti naujinimų",
            "Ieškoma naujinimų…",
            "{app} {running} yra naujausia versija.",
            "Nepavyko patikrinti naujinimų.",
            "Tikrinti dar kartą",
            "Ši įdiegta programa pati neatsinaujina. Atsisiųskite naują versiją iš svetainės.",
            "Pasiektas „GitHub“ užklausų limitas. Bandykite vėliau.",
            "Tikrinti dabar",
            "Naujinimų dar neieškota.",
            "Versijos pastabos",
        ],
    ),
    (
        "pt",
        [
            "Atualização disponível",
            "Atualização",
            "{app} {version} está disponível com as últimas funcionalidades e correções.",
            "Novidades",
            "Todas as versões estão em",
            "de {developer}",
            "Procurar atualizações",
            "A procurar atualizações…",
            "{app} {running} é a versão mais recente.",
            "Não foi possível procurar atualizações.",
            "Verificar novamente",
            "Esta instalação não se atualiza sozinha. Transfira a nova versão a partir do site.",
            "Foi atingido o limite de pedidos do GitHub. Tente novamente mais tarde.",
            "Verificar agora",
            "Ainda não foram procuradas atualizações.",
            "Notas da versão",
        ],
    ),
    (
        "pt-br",
        [
            "Atualização disponível",
            "Atualização",
            "{app} {version} está disponível com os recursos e correções mais recentes.",
            "Novidades",
            "Todas as versões estão em",
            "por {developer}",
            "Procurar atualizações",
            "Procurando atualizações…",
            "{app} {running} é a versão mais recente.",
            "Não foi possível procurar atualizações.",
            "Verificar novamente",
            "Esta instalação não se atualiza sozinha. Baixe a nova versão do site.",
            "O limite de solicitações do GitHub foi atingido. Tente novamente mais tarde.",
            "Verificar agora",
            "As atualizações ainda não foram procuradas.",
            "Notas da versão",
        ],
    ),
];

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    /// Every Tinta release so far is marked as a pre-release on GitHub.
    #[test]
    fn a_newer_preview_is_offered_and_an_older_or_draft_one_is_not() {
        const LIST: &str = r#"[
            {"tag_name":"v9.0.0","prerelease":true,"draft":true,"assets":[]},
            {"tag_name":"v0.20.0","prerelease":true,"draft":false,"assets":[]},
            {"tag_name":"v0.21.0","prerelease":true,"draft":false,"assets":[]}]"#;
        let offered = |running| super::newer(LIST, "owner/app", running).unwrap().map(|release| release.tag);
        assert_eq!(offered("0.20.0").as_deref(), Some("v0.21.0"));
        assert_eq!(offered("0.21.0"), None);
        assert_eq!(offered("0.22.0"), None);
        assert!(super::newer("<html>", "owner/app", "0.20.0").is_err(), "a broken answer is no \"up to date\"");
    }

    #[test]
    fn download_opens_the_site_in_the_interface_language() {
        let page = super::download_page;
        assert_ne!(page("uk"), page("en"));
        assert_ne!(page("ca-valencia"), page("ca"));
        assert_eq!(page("pt_PT"), page("pt"));
        assert_eq!(page("ja"), page("en"));
    }

    #[test]
    fn the_update_dialogs_words_fill_in_only_what_a_catalogue_lacks() {
        static TABLE: &craft_i18n::Embedded = &[("uk", "\tLater\tПізніше\n", "\tWhat's New\tНовини"), ("ja", "", "")];
        let out = super::with_words(TABLE);
        assert_eq!(out[0].2.matches("What's New").count(), 1);
        assert!(out[0].2.contains("Новини\n") && out[0].2.contains("\tUpdate available\tДоступне оновлення\n"));
        assert_eq!(out[1], TABLE[1]);
    }
}
