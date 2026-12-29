//! The three non-photographic desktop illustrations. Keep the native
//! 1680×960 paths, including translucent outlines between the paper layers.
use super::Theme;
use std::fmt::Write;

pub(super) fn drawing(theme: Theme) -> String {
    let (gradient, focus, glow, painting) = match theme {
        Theme::Pink => (["#e49cba", "#f7dce5", "#da82a7"], (81, 29), "#fff5ef", rose()),
        Theme::Paper => (["#e4b37c", "#ffecc5", "#f0c683"], (73, 35), "#fff9e4", dunes()),
        _ => (["#9cb4dd", "#c8e7ff", "#6c94df"], (84, 13), "#fbfeff", folds()),
    };
    let (x, y) = focus;
    let sky = ramp("sky", &gradient);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1680" height="960" viewBox="0 0 1680 960">
<defs>{sky}<radialGradient id="cloud" cx="{x}%" cy="{y}%" r="60%">
<stop stop-color="{glow}"/><stop offset="1" stop-color="{glow}" stop-opacity="0"/>
</radialGradient></defs>
<rect width="1680" height="960" fill="url(#sky)"/>
<rect width="1680" height="960" fill="url(#cloud)"/>
{painting}</svg>"##
    )
}

fn ramp(id: &str, colors: &[&str]) -> String {
    let mut body = format!(r#"<linearGradient id="{id}" x1="0" y1="0" x2="1" y2="1">"#);
    for (i, color) in colors.iter().enumerate() {
        let offset = i as f32 / (colors.len() - 1) as f32;
        let _ = write!(body, r#"<stop offset="{offset}" stop-color="{color}"/>"#);
    }
    body += "</linearGradient>";
    body
}

fn dunes() -> String {
    let ridge = ramp("ridge", &["#daab6b", "#fbde9e", "#e2ab6d"]);
    let dusk = ramp("dusk", &["#ab704d", "#d7965a", "#bf7045"]);
    let mut out = format!(
        r##"<defs>{ridge}{dusk}
<linearGradient id="sun" x1="0" y1="0" x2="0" y2="1">
<stop stop-color="#fffbdb"/><stop offset="1" stop-color="#ffe5a1"/></linearGradient></defs>
<circle cx="1190" cy="363" r="149" fill="url(#sun)"/>
<circle cx="1190" cy="363" r="175" fill="none" stroke="#fff2cf" opacity=".67"/>"##
    );
    for (line, paint, alpha) in [
        (
            "M-40 502 Q225 433 430 550 T840 512 Q966 404 1137 455 T1440 421 Q1575 368 1720 385",
            "#e5b579",
            0.42,
        ),
        (
            "M-40 539 Q180 492 388 580 T970 554 Q1270 471 1390 526 T1720 417",
            "url(#ridge)",
            0.85,
        ),
        (
            "M-40 576 Q222 526 420 629 C698 776 921 514 1147 592 S1484 582 1720 469",
            "#f9ddaa",
            0.9,
        ),
        (
            "M-40 601 Q306 542 518 724 Q675 789 1020 669 C1313 565 1388 783 1720 533",
            "url(#ridge)",
            0.97,
        ),
        (
            "M-40 682 C290 604 443 828 799 786 S1077 664 1312 737 Q1536 767 1720 606",
            "#e9bd87",
            1.,
        ),
        (
            "M-40 760 Q211 638 532 827 C893 1043 1146 643 1442 770 Q1612 813 1720 716",
            "url(#dusk)",
            0.54,
        ),
        (
            "M-40 854 Q95 747 359 858 T893 902 Q1163 812 1430 850 T1720 818",
            "url(#dusk)",
            0.92,
        ),
    ] {
        let _ = write!(
            out,
            r##"<path d="{line} V1000 H-40Z" fill="{paint}" opacity="{alpha}" stroke="#ffebc5"/>"##
        );
    }
    out
}

fn rose() -> String {
    let silk = ramp("silk", &["#fff4f4", "#f7bad8", "#df7ca9", "#bf4e88"]);
    let rose = ramp("rose", &["#fff6f0", "#fbc7d1", "#ec8da8", "#da6d98"]);
    let shade = ramp("shade", &["#ffdee7", "#eda6c9", "#c078aa", "#a7578e"]);
    let mut out =
        format!(r#"<defs>{silk}{rose}{shade}</defs><g transform="translate(1190 528) rotate(-13)">"#);
    for (scale, angle, count) in [(1.18, 6., 8), (0.77, 29., 7), (0.43, 68., 6), (0.21, 79., 5)] {
        for i in 0..count {
            let turn = angle + (i as f32 * 360.) / (count as f32);
            let paint = ["silk", "rose", "shade", "rose"][i % 4];
            let _ = write!(
                out,
                r##"<g transform="rotate({turn}) scale({scale})">
<path d="M0 0 C-162 -95 -364 -413 -171 -530 C52 -664 320 -433 237 -223 Q190 -95 0 0Z" fill="url(#{paint})" opacity=".62" stroke="#fff6fe"/>
<path d="M0 0 C204 -236 117 -437 -63 -498 Q328 -384 0 0Z" fill="#fff6f6" opacity=".21"/>
</g>"##
            );
        }
    }
    out += r##"<circle r="23" fill="#ffdfd0" opacity=".67"/></g>"##;
    out
}

fn folds() -> String {
    let azure = ramp("azure", &["#84c9ff", "#528eef", "#466ed7", "#b1b7f8"]);
    let blue = ramp("blue", &["#caedff", "#81cdff", "#548aed", "#536cd7"]);
    let mist = ramp("mist", &["#e3f7ff", "#e7f1ff", "#bfcafc"]);
    let light = ramp("light", &["#ffffff", "#b9e8ff", "#869bfa"]);
    let mut out = format!("<defs>{azure}{blue}{mist}{light}</defs>");
    for (line, paint, alpha) in [
        (
            "M-60 700 C341 951 464 795 778 401 S1287 -124 1770 168",
            "mist",
            0.92,
        ),
        (
            "M-60 832 C571 1091 546 164 1125 166 S1435 540 1770 68",
            "light",
            0.97,
        ),
        (
            "M-60 891 C526 1040 663 102 1093 213 C1389 288 1471 782 1770 213",
            "azure",
            0.74,
        ),
        (
            "M-60 932 C705 866 721 138 1054 274 S1339 955 1770 374",
            "blue",
            1.,
        ),
        (
            "M-60 995 C402 740 801 885 920 554 C1002 321 923 227 1056 276 S1329 838 1770 488",
            "azure",
            0.88,
        ),
        (
            "M-60 994 C379 731 730 745 956 803 C1238 877 1300 395 1770 342",
            "light",
            0.78,
        ),
        (
            "M-60 1015 C343 757 740 798 949 884 S1357 503 1770 470",
            "mist",
            0.84,
        ),
    ] {
        let _ = write!(
            out,
            r##"<path d="{line} V1040 H-60Z" fill="url(#{paint})" opacity="{alpha}" stroke="#e4f7ff"/>"##
        );
    }
    out
}
