pub(super) fn document() -> String {
    let js = concat!(
        include_str!("../../ui/atmosphere.js"),
        "\n;",
        include_str!("../../ui/train.js"),
        "\n;",
        include_str!("../../ui/scene.js"),
        "\n;",
        include_str!("../../ui/wallpaper.js"),
        "\n;",
        include_str!("../../ui/weather-icon.js"),
        "\n;",
        include_str!("../../ui/sky-badge.js")
    );
    let css = concat!(
        include_str!("../../ui/train.css"),
        "\n",
        include_str!("../../ui/wallpaper.css"),
        "\n",
        include_str!("../../ui/sky-badge.css")
    );
    let digits = digit_font();
    format!(
        r#"<!doctype html><html lang="zh-Hans"><head><meta charset="utf-8">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; base-uri 'none'; form-action 'none'; frame-src 'none'; connect-src 'none'">
        <style>{digits}
{css}</style></head><body><div id="wallpaper"></div>
        <script>{}
        ;window.ipc.postMessage("ready")</script></body></html>"#,
        js.replace("</script", r"<\/script")
    )
}

fn digit_font() -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let number = STANDARD.encode(include_bytes!(
        "../../assets/games/a3/web/src/art/fonts/num.woff2"
    ));
    format!(
        "@font-face {{font-family:BoxNum;src:url(data:font/woff2;base64,{number}) format('woff2');font-display:swap}}"
    )
}

fn title_font() -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let title = STANDARD.encode(include_bytes!("../../assets/desktop/title.woff2"));
    format!(
        "@font-face {{font-family:BoxTitle;src:url(data:font/woff2;base64,{title}) format('woff2');font-display:swap}}"
    )
}

pub(super) fn organizer() -> String {
    let css = concat!(
        include_str!("../../ui/organizer.css"),
        "\n",
        include_str!("../../ui/box-glass.css"),
        "\n",
        include_str!("../../ui/box-editor.css")
    );
    let js = concat!(
        include_str!("../../ui/box-layout.js"),
        "\n;",
        include_str!("../../ui/box-glass.js"),
        "\n;",
        include_str!("../../ui/box-editor.js"),
        "\n;",
        include_str!("../../ui/box-popup.js"),
        "\n;",
        include_str!("../../ui/organizer.js"),
        "\n;",
        include_str!("../../ui/board-bridge.js")
    );
    document()
        .replace("</style>", &format!("{}\n{css}</style>", title_font()))
        .replace(
            "window.ipc.postMessage(\"ready\")",
            &format!(
                "{}\n;window.ipc.postMessage(\"ready\")",
                js.replace("</script", r"<\/script")
            ),
        )
}
