use crate::{Session, block_on};
use gpui::App;
use koeji_core::history::History;
use semver::Version;
use serde_json::Value;
use std::time::Duration;

const PREFERENCE: &str = "check_updates";
pub const RELEASES: &str = "https://github.com/Pranab-kr/koeji/releases/tag/";
const LATEST: &str = "https://api.github.com/repos/Pranab-kr/koeji/releases/latest";

#[derive(Default)]
pub struct Status {
    pub checking: bool,
    pub latest: Option<String>,
    pub dismissed: bool,
}

pub fn enabled(db: &History) -> Result<bool, String> {
    db.get(PREFERENCE)
        .map(|v| v.as_deref() != Some("off"))
        .map_err(|e| e.to_string())
}

fn available(release: &Value, current: &Version) -> Result<Option<String>, ()> {
    let tag = release["tag_name"].as_str().ok_or(())?;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| ())?;
    if release["draft"] != false
        || release["prerelease"] != false
        || !version.pre.is_empty()
        || !version.cmp_precedence(current).is_gt()
    {
        return Ok(None);
    }
    let packages = release["assets"].as_array().ok_or(())?;
    let supported = packages
        .iter()
        .filter_map(|asset| asset["name"].as_str())
        .any(|name| {
            name.starts_with("koeji-")
                && if cfg!(windows) {
                    name.ends_with("-windows-x86_64-setup.exe")
                        || name.ends_with("-windows-x86_64.zip")
                } else {
                    name.ends_with("-linux-x86_64.tar.zst") || name.ends_with("-x86_64.pkg.tar.zst")
                }
        });
    Ok(supported.then(|| tag.to_owned()))
}

async fn latest() -> Result<Option<String>, ()> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(concat!("Koeji/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| ())?;
    let response = client
        .get(LATEST)
        .send()
        .await
        .map_err(|_| ())?
        .error_for_status()
        .map_err(|_| ())?;
    let release = response.json().await.map_err(|_| ())?;
    available(
        &release,
        &Version::parse(env!("CARGO_PKG_VERSION")).map_err(|_| ())?,
    )
}

pub fn start(session: Session, cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.update(|cx| check(session.clone(), false, cx));
            cx.background_executor()
                .timer(Duration::from_secs(86400))
                .await;
        }
    })
    .detach();
}

pub fn check(session: Session, manual: bool, cx: &mut App) {
    if session.release.borrow().checking || session.simulated {
        return;
    }
    session.release.borrow_mut().checking = true;
    cx.spawn(async move |cx| {
        let result = cx
            .background_executor()
            .spawn(async move {
                if !manual
                    && !History::open_no_prune(false)
                        .ok()
                        .and_then(|db| enabled(&db).ok())
                        .unwrap_or(false)
                {
                    return None;
                }
                Some(block_on(latest()))
            })
            .await;
        let mut state = session.release.borrow_mut();
        state.checking = false;
        if let Some(Ok(tag)) = result {
            if state.latest != tag {
                state.dismissed = false;
            }
            state.latest = tag;
        }
        let _ = session.wake.try_send(());
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    #[ignore = "Contacts the public GitHub Releases API"]
    fn live_release_check() {
        assert!(block_on(latest()).is_ok());
    }

    #[test]
    fn offers_only_newer_stable_releases_with_a_platform_package() {
        let current = Version::parse("0.9.0").unwrap();
        let mut release = json!({
            "tag_name":"v0.10.0", "draft":false, "prerelease":false,
            "assets":[{"name":"koeji-0.10.0-windows-x86_64-setup.exe"},
                      {"name":"koeji-0.10.0-linux-x86_64.tar.zst"}]
        });
        assert_eq!(available(&release, &current), Ok(Some("v0.10.0".into())));
        for tag in ["v0.9.0", "v0.8.1", "v1.0.0-beta.1"] {
            release["tag_name"] = json!(tag);
            assert_eq!(available(&release, &current), Ok(None));
        }
        release["tag_name"] = json!("v1.0.0");
        for flag in ["draft", "prerelease"] {
            release[flag] = json!(true);
            assert_eq!(available(&release, &current), Ok(None));
            release[flag] = json!(false);
        }
        let other = if cfg!(windows) {
            "koeji-1.0.0-linux-x86_64.tar.zst"
        } else {
            "koeji-1.0.0-windows-x86_64.zip"
        };
        release["assets"] = json!([{"name":"SHA256SUMS"}, {"name":other}]);
        assert_eq!(available(&release, &current), Ok(None));
        assert!(available(&json!({}), &current).is_err());
    }
}
