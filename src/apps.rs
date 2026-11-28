use gtk::gio;
use gtk::prelude::*;

pub struct App {
    pub info: gio::AppInfo,
    pub name: String,
    lower_name: String,
    keywords: String,
}

pub fn installed() -> Vec<App> {
    let mut apps: Vec<_> = gio::AppInfo::all()
        .into_iter()
        .filter(|app| app.should_show())
        .map(|info| {
            let name = info.display_name().to_string();
            let lower_name = name.to_lowercase();
            let keywords = format!(
                "{lower_name} {} {}",
                info.id().unwrap_or_default(),
                info.description().unwrap_or_default(),
            )
            .to_lowercase();
            App {
                info,
                name,
                lower_name,
                keywords,
            }
        })
        .collect();
    apps.sort_by(|a, b| a.lower_name.cmp(&b.lower_name));
    apps
}

pub fn matches<'a>(apps: &'a [App], phrase: &str) -> Vec<&'a App> {
    let phrase = phrase.to_lowercase();
    let terms: Vec<_> = phrase.split_whitespace().collect();
    let mut matches: Vec<_> = apps
        .iter()
        .filter_map(|app| {
            let rank = if phrase.is_empty() || app.lower_name == phrase {
                0
            } else if app.lower_name.starts_with(&phrase) {
                1
            } else if app.lower_name.contains(&phrase) {
                2
            } else if terms.iter().all(|term| app.keywords.contains(term)) {
                3
            } else {
                return None;
            };
            Some((rank, app))
        })
        .collect();
    matches.sort_by_key(|(rank, _)| *rank);
    matches.into_iter().take(9).map(|(_, app)| app).collect()
}
