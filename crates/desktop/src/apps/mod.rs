//! Installed apps for the App rules screen (frame 12). The list is read on a background
//! thread when the screen opens (never under the Engine mutex).
use std::path::Path;

/// `(bundle id, name)` of an app bundle's `Info.plist`; `None` for an agent or background-only
/// app (never locked, so never listed) or a bundle without an id or a name.
pub fn app_from_info_plist(v: &plist::Value) -> Option<(String, String)> {
    let d = v.as_dictionary()?;
    let flag = |k: &str| d.get(k).and_then(plist::Value::as_boolean) == Some(true);
    if flag("LSUIElement") || flag("LSBackgroundOnly") {
        return None;
    }
    let id = d.get("CFBundleIdentifier")?.as_string()?.trim();
    let name = ["CFBundleDisplayName", "CFBundleName"]
        .iter()
        .find_map(|k| d.get(k)?.as_string().filter(|s| !s.trim().is_empty()))?;
    (!id.is_empty()).then(|| (id.to_string(), name.trim().to_string()))
}

/// The app bundles directly in `dir` and one folder level below it (`/Applications/Foo/Foo.app`).
pub fn scan(dir: &Path, out: &mut Vec<(String, String)>) {
    let entries = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten();
    for e in entries(dir) {
        let path = e.path();
        let inner: Vec<_> = if path.extension().is_some_and(|x| x == "app") {
            vec![path]
        } else if path.is_dir() && !path.is_symlink() {
            entries(&path).map(|e| e.path()).collect()
        } else {
            Vec::new()
        };
        for p in inner
            .iter()
            .filter(|p| p.extension().is_some_and(|x| x == "app"))
        {
            if let Some(app) = plist::Value::from_file(p.join("Contents/Info.plist"))
                .ok()
                .as_ref()
                .and_then(app_from_info_plist)
                && !out.iter().any(|(id, _)| *id == app.0)
            {
                out.push(app);
            }
        }
    }
}

/// Apps in `/Applications`, `/System/Applications` (and their `Utilities`) and
/// `~/Applications`; the first bundle of an id wins.
#[cfg(target_os = "macos")]
pub fn installed() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let home = dirs::home_dir().map(|h| h.join("Applications"));
    for dir in ["/Applications", "/System/Applications"]
        .iter()
        .map(std::path::PathBuf::from)
        .chain(home)
    {
        scan(&dir, &mut out);
    }
    out
}

/// `(bundle id, name)` of the apps in `ids` that are installed, in that order (lock window,
/// plan task 5b). LaunchServices finds them wherever they are.
#[cfg(target_os = "macos")]
pub fn installed_of(ids: &[String]) -> Vec<(String, String)> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSString;
    let ws = NSWorkspace::sharedWorkspace();
    ids.iter()
        .filter_map(|id| {
            let path = ws
                .URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?
                .path()?
                .to_string();
            let info =
                plist::Value::from_file(Path::new(&path).join("Contents/Info.plist")).ok()?;
            app_from_info_plist(&info)
        })
        .collect()
}

/// Opens (launches or brings in front) the app `id`; `false` when it is not installed.
#[cfg(target_os = "macos")]
pub fn open(id: &str) -> bool {
    use objc2_app_kit::{NSWorkspace, NSWorkspaceOpenConfiguration};
    use objc2_foundation::NSString;
    let ws = NSWorkspace::sharedWorkspace();
    let Some(url) = ws.URLForApplicationWithBundleIdentifier(&NSString::from_str(id)) else {
        return false;
    };
    ws.openApplicationAtURL_configuration_completionHandler(
        &url,
        &NSWorkspaceOpenConfiguration::configuration(),
        None,
    );
    true
}

/// shortcut: other OSes offer no app buttons on the lock window until their backends (plan
/// tasks 12, 13) can launch apps.
#[cfg(not(target_os = "macos"))]
pub fn installed_of(_ids: &[String]) -> Vec<(String, String)> {
    Vec::new()
}

#[cfg(not(target_os = "macos"))]
pub fn open(_id: &str) -> bool {
    false
}

/// shortcut: other OS lists come with their backends (plan tasks 12, 13).
#[cfg(not(target_os = "macos"))]
pub fn installed() -> Vec<(String, String)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_plist_rules() {
        let v = |s: &str| plist::Value::from_reader_xml(s.as_bytes()).unwrap();
        let chrome = v(
            r#"<plist><dict><key>CFBundleIdentifier</key><string>com.google.Chrome</string><key>CFBundleName</key><string>Google Chrome</string></dict></plist>"#,
        );
        assert_eq!(
            app_from_info_plist(&chrome),
            Some(("com.google.Chrome".into(), "Google Chrome".into()))
        );
        let agent = v(
            r#"<plist><dict><key>CFBundleIdentifier</key><string>x.agent</string><key>CFBundleName</key><string>A</string><key>LSUIElement</key><true/></dict></plist>"#,
        );
        assert_eq!(app_from_info_plist(&agent), None);
        let display = v(
            r#"<plist><dict><key>CFBundleIdentifier</key><string>a.b</string><key>CFBundleName</key><string>ab</string><key>CFBundleDisplayName</key><string>A B</string></dict></plist>"#,
        );
        assert_eq!(app_from_info_plist(&display).unwrap().1, "A B");
        let no_name =
            v(r#"<plist><dict><key>CFBundleIdentifier</key><string>a.b</string></dict></plist>"#);
        assert_eq!(app_from_info_plist(&no_name), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_mac_lists_its_own_apps() {
        let apps = installed();
        // `/System/Applications/Utilities` is one level below `/System/Applications`.
        assert!(apps.iter().any(|(id, _)| id == "com.apple.TextEdit"));
        assert!(apps.iter().any(|(id, _)| id == "com.apple.ActivityMonitor"));
        assert!(!apps.iter().any(|(id, _)| id == "com.apple.dock"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn installed_of_keeps_order_and_skips_missing() {
        let ids = [
            "com.apple.FaceTime",
            "com.example.not-installed",
            "com.apple.AddressBook",
        ];
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            installed_of(&ids),
            [
                ("com.apple.FaceTime".to_string(), "FaceTime".to_string()),
                ("com.apple.AddressBook".to_string(), "Contacts".to_string())
            ]
        );
    }
}
