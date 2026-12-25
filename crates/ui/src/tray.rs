use crate::{Event, Sender};
use koeji_core::Command;

const MENU: [(&str, &str); 5] = [
    ("open", "Open Koeji"),
    ("toggle", "Start / stop dictation"),
    ("cancel", "Cancel dictation"),
    ("copy-last", "Copy last transcript"),
    ("quit", "Quit Koeji"),
];

fn dispatch(tx: &Sender, id: &str) {
    if id == "open" {
        let _ = tx.try_send(Event::Open);
    } else if let Some(cmd) = Command::parse(id) {
        let _ = tx.try_send(Event::Control(cmd));
    }
}

pub fn icon() -> image::RgbaImage {
    image::load_from_memory(include_bytes!("../icon.png"))
        .expect("Koeji icon")
        .into_rgba8()
}

#[cfg(target_os = "linux")]
pub fn start(tx: Sender) -> impl Sized {
    use ksni::blocking::TrayMethods;
    struct Tray(Sender);
    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "koeji".into()
        }
        fn title(&self) -> String {
            "Koeji".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            let mut image = icon();
            for pixel in image.pixels_mut() {
                pixel.0.rotate_right(1);
            }
            vec![ksni::Icon {
                width: image.width() as i32,
                height: image.height() as i32,
                data: image.into_raw(),
            }]
        }
        fn activate(&mut self, _: i32, _: i32) {
            dispatch(&self.0, "open");
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            MENU.into_iter()
                .map(|(id, label)| {
                    ksni::menu::StandardItem {
                        label: label.into(),
                        activate: Box::new(move |tray: &mut Tray| dispatch(&tray.0, id)),
                        ..Default::default()
                    }
                    .into()
                })
                .collect()
        }
    }
    // X11 sessions without a status notifier can still reopen via a second launch.
    Tray(tx)
        .spawn()
        .map_err(|e| eprintln!("Tray unavailable: {e}"))
        .ok()
}

#[cfg(windows)]
pub fn start(tx: Sender) -> Option<tray_icon::TrayIcon> {
    use tray_icon::{
        menu::{Menu, MenuEvent, MenuItem},
        *,
    };
    let menu = Menu::new();
    for (id, label) in MENU {
        menu.append(&MenuItem::with_id(id, label, true, None))
            .ok()?;
    }
    let image = icon();
    let icon = Icon::from_rgba(image.clone().into_raw(), image.width(), image.height()).ok()?;
    let clicks = tx.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if matches!(
            event,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
        ) {
            dispatch(&clicks, "open");
        }
    }));
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        dispatch(&tx, event.id.as_ref())
    }));
    TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("Koeji")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()
}
