// Конфиг niri для экрана входа (`yami-greet kdl`, его пишет greet-session при каждом старте).
// Свой файл niri вида не читает: из look.json берутся только мониторы (то, что написал шелл в
// ~/.config/yami/niri/outputs.kdl) и раскладки, и каждое значение проверяется по белому списку символов.
// Иначе файл пользователя мог бы дать niri экрана входа spawn или бинд — а он видит пароли всех.
// --plain: без мониторов, раскладок и ключей новых niri (если полный конфиг не прошёл проверку).

use serde_json::Value;

fn ok_chars(s: &str, extra: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

const TRANSFORMS: [&str; 8] = ["normal", "90", "180", "270", "flipped", "flipped-90", "flipped-180", "flipped-270"];

/// блоки output из outputs.kdl шелла: имя, off, mode, scale, transform, position
pub fn outputs(text: &str) -> String {
    let mut out = String::new();
    let mut open = false;
    for l in text.lines().map(str::trim).take(400) {
        if let Some(rest) = l.strip_prefix("output \"") {
            if open {
                out += "}\n";
            }
            open = false;
            let Some(name) = rest.strip_suffix("\" {") else { continue };
            if !ok_chars(name, " -_.", 96) {
                continue;
            }
            out += &format!("output \"{name}\" {{\n");
            open = true;
            continue;
        }
        if !open {
            continue;
        }
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.as_slice() {
            ["}"] => {
                out += "}\n";
                open = false;
            }
            ["off"] => out += "    off\n",
            ["mode", m] => {
                let m = m.trim_matches('"');
                let good = m.split_once('x').and_then(|(a, b)| Some((a, b.split_once('@')?))).is_some_and(|(a, (b, r))| {
                    a.parse::<u32>().is_ok_and(|v| v <= 16384) && b.parse::<u32>().is_ok_and(|v| v <= 16384) && r.parse::<f64>().is_ok_and(|v| (1.0..=1000.0).contains(&v))
                });
                if good {
                    out += &format!("    mode \"{m}\"\n");
                }
            }
            ["scale", s] => {
                if let Some(v) = s.parse::<f64>().ok().filter(|v| (0.25..=8.0).contains(v)) {
                    out += &format!("    scale {v}\n");
                }
            }
            ["transform", t] => {
                let t = t.trim_matches('"');
                if TRANSFORMS.contains(&t) {
                    out += &format!("    transform \"{t}\"\n");
                }
            }
            ["position", x, y] => {
                let n = |s: &str, k: &str| s.strip_prefix(k).and_then(|v| v.parse::<i32>().ok()).filter(|v| v.unsigned_abs() <= 65536);
                if let (Some(x), Some(y)) = (n(x, "x="), n(y, "y=")) {
                    out += &format!("    position x={x} y={y}\n");
                }
            }
            _ => {}
        }
    }
    if open {
        out += "}\n";
    }
    out
}

/// имена разъёмов, к которым сейчас подключён экран (/sys/class/drm/card1-eDP-1/status)
fn connected(drm: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(drm)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| std::fs::read_to_string(e.path().join("status")).is_ok_and(|s| s.trim() == "connected"))
        .filter_map(|e| Some(e.file_name().to_str()?.split_once('-')?.1.to_string()))
        .collect();
    v.sort();
    v
}

/// Выключенный в настройках экран остаётся выключенным, только если светит другой: монитор вынули,
/// а встроенный выключен — экрана входа не было бы видно вовсе. here пуст — спросить не у кого, как есть
fn keep_lit(blocks: &str, here: &[String]) -> String {
    let off = |n: &str| blocks.contains(&format!("output \"{n}\" {{\n    off\n"));
    if here.is_empty() || here.iter().any(|n| !off(n)) {
        return blocks.to_string();
    }
    blocks.lines().filter(|l| l.trim() != "off").map(|l| format!("{l}\n")).collect()
}

fn q(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// весь конфиг; me — путь к yami-greet
pub fn config(look: &Value, plain: bool, me: &str) -> String {
    let s = |k: &str| look.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let mut c = String::from("// yami-greet: niri of the login screen (written by `yami-greet kdl` at every start)\n\n");
    c += "hotkey-overlay {\n    skip-at-startup\n}\nprefer-no-csd\nscreenshot-path null\nanimations {\n    off\n}\n";
    if !plain {
        // ключи niri 25.x: без них старый niri конфиг не примет, тогда идёт --plain
        c += "config-notification {\n    disable-failed\n}\nxwayland-satellite {\n    off\n}\n";
        // чёрный: из него экран входа проявляется и в него уходит (между ним и сеансом — тоже чёрный)
        c += "layout {\n    background-color \"#000000\"\n}\n";
    }
    if std::path::Path::new("/usr/share/icons/yami-cursor/cursors").is_dir() {
        c += "cursor {\n    xcursor-theme \"yami-cursor\"\n    xcursor-size 24\n    hide-when-typing\n}\n";
    }
    c += "input {\n    keyboard {\n";
    let (lay, var, opt) = (s("kbLayout"), s("kbVariant"), s("kbSwitch"));
    if !plain && ok_chars(&lay, ",_-()", 120) {
        c += &format!("        xkb {{\n            layout {}\n", q(&lay));
        // вариант раскладки системы (dvorak, colemak): пароль набирается так же, как в сеансе
        if !var.is_empty() && ok_chars(&var, ",_-", 120) {
            c += &format!("            variant {}\n", q(&var));
        }
        if ok_chars(&opt, ",_-():", 200) {
            c += &format!("            options {}\n", q(&opt));
        }
        c += "        }\n";
    }
    if !plain && look.get("greetNumlock").and_then(|v| v.as_bool()).unwrap_or(true) {
        c += "        numlock\n";
    }
    c += "    }\n    touchpad {\n        tap\n    }\n}\n";
    if !plain {
        c += &keep_lit(&outputs(&s("outputs")), &connected(std::path::Path::new("/sys/class/drm")));
    }
    // экран входа вышел (вошли, упал, выключают) — niri следом; код выхода — greet-session (в свою
    // папку XDG_RUNTIME_DIR, её создаёт greet-session; без неё — никуда, не в общий /tmp). niri
    // отдаёт запущенным /dev/null: сообщения экрана входа — в журнал greet-session (YAMI_GREET_LOG)
    c += &format!(
        "\nspawn-at-startup \"sh\" \"-c\" {} {}\n",
        q("\"$0\" 2>>\"${YAMI_GREET_LOG:-/dev/null}\"; rc=$?; [ -d \"$XDG_RUNTIME_DIR\" ] && echo $rc >\"$XDG_RUNTIME_DIR/yami-greet.rc\"; \"${YAMI_GREET_NIRI:-niri}\" msg action quit --skip-confirmation"),
        q(me)
    );
    c
}

#[cfg(test)]
mod tests {
    /// выключенный экран не остаётся единственным: без второго монитора встроенный светит
    #[test]
    fn the_only_screen_is_lit() {
        let o = super::outputs("output \"eDP-1\" {\n    off\n}\n\noutput \"HDMI-A-1\" {\n    mode \"1920x1080@60.000\"\n}\n");
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(super::keep_lit(&o, &v(&["HDMI-A-1", "eDP-1"])), o);
        assert_eq!(super::keep_lit(&o, &v(&["DP-7", "eDP-1"])), o);
        assert_eq!(super::keep_lit(&o, &[]), o);
        let lit = super::keep_lit(&o, &v(&["eDP-1"]));
        assert!(!lit.contains("off") && lit.contains("output \"eDP-1\" {\n}\n") && lit.contains("mode"), "{lit}");
    }

    /// вариант раскладки системы доходит до niri экрана входа; лишнее в нём — нет
    #[test]
    fn layout_variant() {
        let c = super::config(&serde_json::json!({"kbLayout": "us,ru", "kbVariant": "dvorak,", "kbSwitch": "grp:alt_shift_toggle"}), false, "/x");
        assert!(c.contains("layout \"us,ru\"\n            variant \"dvorak,\"\n"));
        let c = super::config(&serde_json::json!({"kbLayout": "us", "kbVariant": "x\" }\nspawn"}), false, "/x");
        assert!(!c.contains("variant") && !c.contains("spawn \""));
    }

    #[test]
    fn outputs_whitelist() {
        let t = "// yami\n\noutput \"DP-2\" {\n    mode \"1920x1080@180.000\"\n    scale 1\n    transform \"normal\"\n    position x=0 y=0\n    variable-refresh-rate on-demand=true\n}\n\noutput \"HDMI-A-1\" {\n    off\n}\nspawn-at-startup \"evil\"\noutput \"x\\\" { spawn\" {\n    mode \"1x1@60;rm\"\n}\n";
        let o = super::outputs(t);
        assert!(o.contains("output \"DP-2\" {\n    mode \"1920x1080@180.000\"\n    scale 1\n    transform \"normal\"\n    position x=0 y=0\n}\n"));
        assert!(o.contains("output \"HDMI-A-1\" {\n    off\n}"));
        assert!(!o.contains("evil") && !o.contains("spawn") && !o.contains("1x1"));
    }
}
