//! Query accessibility states only. Never read the editor's contents.
use atspi_proxies::{
    accessible::{AccessibleProxy, ObjectRefExt},
    bus::BusProxy,
    common::{Role, State},
};
use std::time::Duration;
use zbus::{Connection, connection::Builder};

pub async fn editable() -> bool {
    matches!(
        tokio::time::timeout(Duration::from_millis(600), probe()).await,
        Ok(Ok(true))
    )
}

async fn probe() -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    let desktop = Connection::session().await?;
    let address = BusProxy::new(&desktop).await?.get_address().await?;
    let bus = Builder::address(address.as_str())?.build().await?;
    let root = AccessibleProxy::builder(&bus)
        .destination("org.a11y.atspi.Registry")?
        .build()
        .await?;
    let mut nodes = Vec::new();
    for app in root.get_children().await? {
        let Ok(app) = app.as_accessible_proxy(&bus).await else {
            continue;
        };
        for window in app.get_children().await.unwrap_or_default() {
            let Ok(frame) = window.as_accessible_proxy(&bus).await else {
                continue;
            };
            if frame
                .get_state()
                .await
                .is_ok_and(|s| s.contains(State::Active))
            {
                nodes.push(window);
            }
        }
    }
    // Ambiguous active windows and inaccessible controls require manual delivery.
    if nodes.len() != 1 {
        return Ok(false);
    }
    for _ in 0..1024 {
        let Some(node) = nodes.pop() else { break };
        let Ok(element) = node.as_accessible_proxy(&bus).await else {
            continue;
        };
        let Ok(states) = element.get_state().await else {
            continue;
        };
        if states.contains(State::Focused) {
            let role = element.get_role().await?;
            return Ok(role != Role::PasswordText
                && !states.contains(State::ReadOnly)
                && (states.contains(State::Editable) || role == Role::Terminal));
        }
        nodes.extend(element.get_children().await.unwrap_or_default());
    }
    Ok(false)
}
