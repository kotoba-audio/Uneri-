//! Fichiers de l'interface web, embarqués dans l'exécutable.
//!
//! Développement : `KOTOBA_UNERI_UI_DIR=app/ui` les lit depuis le disque à la place,
//! il suffit alors d'appuyer sur F5 dans la fenêtre pour voir ses modifications.

use std::borrow::Cow;

use wry::http::{header::CONTENT_TYPE, Request, Response};

const FILES: &[(&str, &str, &[u8])] = &[
    ("index.html", "text/html; charset=utf-8", include_bytes!("../ui/index.html")),
    ("style.css", "text/css; charset=utf-8", include_bytes!("../ui/style.css")),
    ("rack.css", "text/css; charset=utf-8", include_bytes!("../ui/rack.css")),
    ("vista.css", "text/css; charset=utf-8", include_bytes!("../ui/vista.css")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
    // Images des thèmes Uneri et Vista, rendues par scripts/studio-render.sh.
    ("rack/rack.webp", "image/webp", include_bytes!("../ui/rack/rack.webp")),
    ("rack/floor.webp", "image/webp", include_bytes!("../ui/rack/floor.webp")),
    ("rack/glow.webp", "image/webp", include_bytes!("../ui/rack/glow.webp")),
    ("rack/silk.webp", "image/webp", include_bytes!("../ui/rack/silk.webp")),
];

macro_rules! photos {
    ($($id:literal)*) => {
        /// Photos d'artistes sous licence libre (crédits dans ui/artists/credits.json).
        const PHOTOS: &[(&str, &str, &[u8])] = &[
            $((concat!("artists/", $id, ".webp"), "image/webp", include_bytes!(concat!("../ui/artists/", $id, ".webp")))),*
        ];
    };
}
photos! {
    "abasi" "angus" "auerbach" "ballou" "borland" "burton" "carpenter" "chancellor"
    "cobain" "corgan" "dale" "demarco" "dimebag" "dwyer" "edge" "flea"
    "frusciante" "gilmour" "greenwood" "guthrie" "hendrix" "hetfield" "homme" "howard"
    "iommi" "jones" "knopfler" "lacy" "lemmy" "marr" "mascis" "may"
    "moctar" "morello" "omalley" "page" "parker" "paternoster" "pike" "ray"
    "rodgers" "rundle" "shields" "slash" "smith" "speer" "srv" "stvincent"
    "summers" "thordendal" "vanhalen" "wata" "white" "wray" "young"
}

/// Adresse de départ : sous Windows, WebView2 expose les protocoles personnalisés en
/// `http://<nom>.localhost`.
#[cfg(windows)]
pub const START_URL: &str = "http://or.localhost/";
#[cfg(not(windows))]
pub const START_URL: &str = "or://localhost/";

pub fn serve(req: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = req.uri().path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };

    let Some((name, mime, embedded)) = FILES.iter().chain(PHOTOS).find(|(n, _, _)| *n == path) else {
        return Response::builder().status(404).body(Cow::Borrowed(&b"introuvable"[..])).unwrap();
    };

    let body: Cow<'static, [u8]> = match std::env::var_os("KOTOBA_UNERI_UI_DIR") {
        Some(dir) => {
            std::fs::read(std::path::Path::new(&dir).join(name)).map(Cow::Owned).unwrap_or(Cow::Borrowed(embedded))
        }
        None => Cow::Borrowed(embedded),
    };
    Response::builder().header(CONTENT_TYPE, *mime).body(body).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une photo sans crédit ne respecterait pas sa licence ; un crédit sans photo serait un trou.
    #[test]
    fn every_photo_is_embedded_and_credited() {
        let mut embedded: Vec<_> = PHOTOS.iter().map(|(name, _, _)| name[8..name.len() - 5].to_string()).collect();
        embedded.sort();
        let catalog = crate::state::catalog();
        let mut credited: Vec<_> = catalog["artists"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["photo"]["by"].is_string() && a["photo"]["lic"].is_string())
            .map(|a| a["id"].as_str().unwrap().to_string())
            .collect();
        credited.sort();
        assert_eq!(embedded, credited);
    }
}
