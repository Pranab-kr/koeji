use super::*;
use gpui_component::{
    IndexPath, Sizable,
    select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState},
};

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub dark: bool,
    pub bg: u32,
    pub side: u32,
    pub card: u32,
    pub text: u32,
    pub muted: u32,
    pub line: u32,
    pub hover: u32,
    pub accent: u32,
    pub selected: u32,
    pub soft: u32,
    pub danger: u32,
    pub alert: u32,
}

pub(super) fn column() -> Div {
    div().flex().flex_col().flex_none().min_w_0()
}
pub(super) fn row() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .min_w_0()
}
pub(super) fn title(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(px(size))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}
#[derive(IntoElement)]
struct Glyph(Svg);
impl RenderOnce for Glyph {
    fn render(self, w: &mut Window, _: &mut App) -> impl IntoElement {
        self.0.text_color(w.text_style().color)
    }
}

pub(super) fn icon(name: &str, size: f32) -> impl IntoElement + use<> {
    Glyph(symbol(name, size))
}

pub(super) fn brand_image() -> std::sync::Arc<RenderImage> {
    static ICON: std::sync::OnceLock<std::sync::Arc<RenderImage>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let mut rgba = crate::tray::icon();
        for pixel in rgba.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        std::sync::Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]))
    })
    .clone()
}

pub(super) fn brand(size: f32) -> Img {
    img(brand_image()).size(px(size)).flex_none()
}

fn symbol(name: &str, size: f32) -> Svg {
    const HISTORY_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 3v6h6 M3.5 9A9 9 0 1 1 3.8 16 M12 7v5l3 2"/></svg>"#;
    const TRASH_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18 M9 6V3h6v3 M5 6l1 15h12l1-15 M10 10v7 M14 10v7"/></svg>"#;
    const GROQ_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M20 12a8 8 0 1 0-8 8h5v-8h-5"/></svg>"#;
    const OPENAI_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2 21 7v10l-9 5-9-5V7zM7 9l5-3 5 3v6l-5 3-5-3z"/></svg>"#;
    const GEMINI_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2Q13 11 22 12Q13 13 12 22Q11 13 2 12Q11 11 12 2Z"/></svg>"#;

    let inline = match name {
        "history" => Some(HISTORY_SVG),
        "trash-2" => Some(TRASH_SVG),
        "groq" => Some(GROQ_SVG),
        "openai" => Some(OPENAI_SVG),
        "gemini" => Some(GEMINI_SVG),
        _ => None,
    };
    if let Some(bytes) = inline {
        return svg().data(bytes).size(px(size)).flex_none();
    }
    let path: SharedString = match name {
        "arrow-left" => "icons/arrow-left.svg".into(),
        "arrow-right" => "icons/arrow-right.svg".into(),
        "audio-lines" => "icons/audio-lines.svg".into(),
        "book-open" => "icons/book-open.svg".into(),
        "chart-no-axes-column" => "icons/chart-no-axes-column.svg".into(),
        "check" => "icons/check.svg".into(),
        "chevron-down" => "icons/chevron-down.svg".into(),
        "chevron-right" => "icons/chevron-right.svg".into(),
        "clock" => "icons/clock.svg".into(),
        "cloud" => "icons/cloud.svg".into(),
        "code-xml" => "icons/code-xml.svg".into(),
        "copy" => "icons/copy.svg".into(),
        "download" => "icons/download.svg".into(),
        "file-text" => "icons/file-text.svg".into(),
        "hard-drive" => "icons/hard-drive.svg".into(),
        "house" => "icons/house.svg".into(),
        "keyboard" => "icons/keyboard.svg".into(),
        "layers" => "icons/layers.svg".into(),
        "mic" => "icons/mic.svg".into(),
        "monitor" => "icons/monitor.svg".into(),
        "moon" => "icons/moon.svg".into(),
        "pencil" => "icons/pencil.svg".into(),
        "plus" => "icons/plus.svg".into(),
        "power" => "icons/power.svg".into(),
        "refresh-cw" => "icons/refresh-cw.svg".into(),
        "rotate-ccw" => "icons/rotate-ccw.svg".into(),
        "search" => "icons/search.svg".into(),
        "settings-2" => "icons/settings-2.svg".into(),
        "shield-check" => "icons/shield-check.svg".into(),
        "square" => "icons/square.svg".into(),
        "sun" => "icons/sun.svg".into(),
        _ => format!("icons/{name}.svg").into(),
    };
    svg().path(path).size(px(size)).flex_none()
}
pub(super) fn caps(label: &str) -> Div {
    row().gap(px(3.)).children(label.split('+').map(|key| {
        div()
            .rounded(px(5.))
            .bg(rgba(0x90b7a022))
            .border_1()
            .border_b_2()
            .border_color(rgba(0x869c915c))
            .py(px(2.))
            .px(px(5.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .child(key.to_owned())
    }))
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                bg: 0x191a19,
                side: 0x141514,
                card: 0x222422,
                text: 0xf1f0ea,
                muted: 0xb9bdb6,
                line: 0x383b37,
                hover: 0x303530,
                accent: 0xc8d9c8,
                selected: 0x303530,
                soft: 0x2a2d2a,
                danger: 0xefaea4,
                alert: 0x482d2b,
            }
        } else {
            Self {
                dark,
                bg: 0xfbfaf8,
                side: 0xf1f0ec,
                card: 0xffffff,
                text: 0x222723,
                muted: 0x676c66,
                line: 0xdcded9,
                hover: 0xe4ebe5,
                accent: 0x454b45,
                selected: 0xffffff,
                soft: 0xe5eee6,
                danger: 0xaa3746,
                alert: 0xfcebe7,
            }
        }
    }
    pub fn card(self) -> Div {
        column()
            .rounded(px(15.))
            .border_1()
            .border_color(rgb(self.line))
            .bg(rgb(self.card))
            .px(px(24.))
            .py(px(22.))
    }
    pub fn small(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_color(rgb(self.muted))
            .text_size(px(13.))
            .child(text.into())
    }
    pub fn alert(self, text: impl Into<SharedString>) -> Div {
        column()
            .gap(px(6.))
            .bg(rgb(self.alert))
            .text_color(rgb(self.danger))
            .rounded(px(10.))
            .px(px(16.))
            .py(px(13.))
            .child(text.into())
    }
    pub fn button(
        self,
        label: &'static str,
        symbol: &'static str,
        cx: &Cx,
        action: impl Fn(&mut Dashboard, &mut Window, &mut Cx) + 'static,
    ) -> Stateful<Div> {
        self.base_button(label, symbol, cx, action)
            // Changing position on hover displaces absolute controls such as Refresh.
            .hover(move |d| d.bg(rgb(self.hover)))
    }
    pub fn base_button(
        self,
        label: &'static str,
        symbol: &'static str,
        cx: &Cx,
        action: impl Fn(&mut Dashboard, &mut Window, &mut Cx) + 'static,
    ) -> Stateful<Div> {
        row()
            .id(label)
            .role(Role::Button)
            .aria_label(if label.is_empty() {
                match symbol {
                    "keyboard" => "Record shortcut",
                    "audio-lines" => "Change model",
                    "copy" => "Copy transcript",
                    "pencil" => "Edit rule",
                    "trash-2" => "Delete",
                    _ => symbol,
                }
            } else {
                label
            })
            .cursor_pointer()
            .justify_center()
            .gap(px(8.))
            .rounded(px(9.))
            .border_1()
            .border_color(rgb(self.line))
            .bg(rgb(self.card))
            .py(px(9.))
            .px(px(13.))
            .font_weight(FontWeight::BOLD)
            .whitespace_nowrap()
            .active(|d| d.opacity(0.78))
            .tab_index(0)
            .focus_visible(|d| d.border_color(rgb(0x6cb78d)))
            .when(!symbol.is_empty(), |d| {
                d.child(icon(
                    symbol,
                    if symbol == "audio-lines" { 15. } else { 18. },
                ))
            })
            .when(!label.is_empty(), |d| d.child(label))
            .on_click(cx.listener(move |s, _, w, cx| {
                action(s, w, cx);
                cx.notify();
            }))
    }
    pub fn link(
        self,
        label: &'static str,
        symbol: &'static str,
        cx: &Cx,
        action: impl Fn(&mut Dashboard, &mut Window, &mut Cx) + 'static,
    ) -> Stateful<Div> {
        self.button(label, symbol, cx, action)
            .bg(transparent_black())
            .border_0()
            .text_size(px(13.))
            .text_color(rgb(self.accent))
            .py(px(6.))
            .px(px(8.))
    }
    pub fn primary(
        self,
        label: &'static str,
        symbol: &'static str,
        cx: &Cx,
        action: impl Fn(&mut Dashboard, &mut Window, &mut Cx) + 'static,
    ) -> Stateful<Div> {
        self.base_button(label, symbol, cx, action)
            .bg(rgb(0xc8d9c8))
            .border_color(transparent_black())
            .text_color(rgb(0x222422))
            .hover(|d| d.bg(rgb(0xe0f3e0)))
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Choice {
    value: String,
    label: String,
    icon: &'static str,
    detail: String,
}
impl Choice {
    pub fn new(value: impl Into<String>, label: impl Into<String>, icon: &'static str) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            icon,
            detail: String::new(),
        }
    }
    pub fn size(mut self, mb: u32) -> Self {
        self.detail = format!("{mb} MB");
        self
    }
    fn caption(&self) -> Div {
        row()
            .w_full()
            .gap(px(12.))
            .child(icon(self.icon, 18.))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .child(self.label.clone()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .opacity(0.75)
                    .child(self.detail.clone()),
            )
    }
}
impl SelectItem for Choice {
    type Value = String;
    fn value(&self) -> &String {
        &self.value
    }
    fn title(&self) -> SharedString {
        self.label.clone().into()
    }
    fn display_title(&self) -> Option<AnyElement> {
        Some(self.caption().into_any_element())
    }
    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.caption()
    }
}
pub(super) struct Picker {
    state: Entity<SelectState<SearchableVec<Choice>>>,
    choices: Vec<Choice>,
    value: String,
}
impl Dashboard {
    pub(super) fn picker(
        &mut self,
        label: &'static str,
        value: String,
        choices: Vec<Choice>,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Div {
        if self
            .pickers
            .get(label)
            .is_none_or(|old| old.choices != choices || old.value != value)
        {
            let index = choices
                .iter()
                .position(|v| v.value == value)
                .map(|n| IndexPath::default().row(n));
            let state = cx.new(|cx| {
                SelectState::new(SearchableVec::from(choices.clone()), index, w, cx)
                    .searchable(choices.len() > 7)
            });
            cx.subscribe_in(
                &state,
                w,
                move |this, _, event: &SelectEvent<SearchableVec<Choice>>, w, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event {
                        this.choose(label, value, w, cx);
                        cx.notify();
                    }
                },
            )
            .detach();
            self.pickers.insert(
                label,
                Picker {
                    state,
                    choices,
                    value,
                },
            );
        }
        column().gap(px(7.)).child(title(label, 14.)).child(
            Select::new(&self.pickers[label].state)
                .accessibility_label(label)
                .search_placeholder(format!("Search {}s", label.to_lowercase()))
                .menu_max_h(px(330.))
                .disabled(!self.progress.is_empty())
                .w_full()
                .h(px(45.)),
        )
    }

    pub(super) fn field(
        &mut self,
        label: &'static str,
        placeholder: impl Into<String>,
        value: String,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Input {
        let state = self.fields.entry(label).or_insert_with(|| {
            let state = cx.new(|cx| {
                InputState::new(w, cx)
                    .default_value(value)
                    .placeholder(placeholder.into())
                    .masked(label == "API key")
            });
            cx.subscribe_in(&state, w, move |this, field, event: &InputEvent, w, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let value = field.read(cx).value().to_string();
                match label {
                    "Search history" => {
                        this.query = value;
                        this.refresh(None, w, cx);
                    }
                    "Test phrase" => this.update_preview(cx),
                    "API key" | "Full endpoint" | "Custom model ID" => {
                        this.edit_cloud(label, value, w, cx)
                    }
                    _ => {}
                }
                cx.notify();
            })
            .detach();
            state
        });
        Input::new(state)
            .aria_label(label)
            .disabled(
                !self.progress.is_empty() && label != "Search history" && label != "Test phrase",
            )
            .with_size(gpui_component::Size::Large)
    }
    pub(super) fn area(
        &mut self,
        label: &'static str,
        value: String,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Textarea {
        let state = self.areas.entry(label).or_insert_with(|| {
            let state = cx.new(|cx| TextareaState::new(w, cx).default_value(value));
            if label == "Instructions" {
                cx.subscribe(&state, |this, area, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = area.read(cx).value().to_string();
                        let profile = &mut this.draft.profile;
                        match profile.mode {
                            Mode::Raw => (),
                            Mode::Clean => profile.clean = value,
                            Mode::Structured => profile.structured = value,
                            Mode::Custom => profile.custom = value,
                        }
                    }
                })
                .detach();
            }
            state
        });
        Textarea::new(state)
            .aria_label(label)
            .disabled(!self.progress.is_empty())
            .h(px(120.))
    }
}

#[core::prelude::v1::test]
fn brand_icon_decodes_to_bgra_render_image() {
    let image = brand_image();
    assert_eq!(
        image.size(0),
        gpui::size(DevicePixels(256), DevicePixels(256))
    );
}
