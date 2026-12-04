pub fn get_embedded_ui(rel: &str) -> Option<&'static [u8]> {
    match rel {
        "index.html" => Some(include_bytes!("../ui/index.html")),
        "assets/3f41b5176da2298229ee.png" => Some(include_bytes!("../ui/assets/3f41b5176da2298229ee.png")),
        "assets/66e6fc77e3943231ad6f.png" => Some(include_bytes!("../ui/assets/66e6fc77e3943231ad6f.png")),
        "assets/96808476ef4148ffbdb0.png" => Some(include_bytes!("../ui/assets/96808476ef4148ffbdb0.png")),
        "assets/dd93c2f3307960f8fda0.png" => Some(include_bytes!("../ui/assets/dd93c2f3307960f8fda0.png")),
        "assets/favicon.ico" => Some(include_bytes!("../ui/assets/favicon.ico")),
        "js/app.js" => Some(include_bytes!("../ui/js/app.js")),
        "js/mods.js" => Some(include_bytes!("../ui/js/mods.js")),
        "js/servers.js" => Some(include_bytes!("../ui/js/servers.js")),
        "js/settings.js" => Some(include_bytes!("../ui/js/settings.js")),
        "styles/main.css" => Some(include_bytes!("../ui/styles/main.css")),
        "styles/mods.css" => Some(include_bytes!("../ui/styles/mods.css")),
        "styles/servers.css" => Some(include_bytes!("../ui/styles/servers.css")),
        "styles/settings.css" => Some(include_bytes!("../ui/styles/settings.css")),
        _ => None,
    }
}
