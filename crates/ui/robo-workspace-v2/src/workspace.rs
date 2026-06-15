use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyView, App, Context, EventEmitter, FocusHandle, Focusable,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Window, ease_out_quint, prelude::*,
    px,
};
use theme::{self, ActiveTheme};
use ui::prelude::*;
use ui::{h_flex, v_flex};

const RESIZE_HANDLE: f32 = 6.0;

pub struct PanelEntry {
    pub view: AnyView,
    pub name: String,
    pub icon: Option<ui::IconName>,
}

#[derive(Clone, Copy)]
enum ResizeTarget {
    Left,
    Right,
    Bottom,
}

struct ResizeState {
    target: ResizeTarget,
    start: gpui::Point<gpui::Pixels>,
}

pub struct Workspace {
    focus_handle: FocusHandle,
    titlebar: Option<AnyView>,
    titlebar_visible: bool,
    center: Option<AnyView>,
    status_bar: Option<AnyView>,
    left_panels: Vec<PanelEntry>,
    right_panels: Vec<PanelEntry>,
    bottom_panels: Vec<PanelEntry>,
    left_open: bool,
    right_open: bool,
    bottom_open: bool,
    center_focused: bool,
    left_active: usize,
    right_active: usize,
    bottom_active: usize,
    left_size: gpui::Pixels,
    right_size: gpui::Pixels,
    bottom_size: gpui::Pixels,
    resizing: Option<ResizeState>,
}

impl Workspace {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            titlebar: None,
            titlebar_visible: true,
            center: None,
            status_bar: None,
            left_panels: Vec::new(),
            right_panels: Vec::new(),
            bottom_panels: Vec::new(),
            left_open: false,
            right_open: false,
            bottom_open: false,
            center_focused: false,
            left_active: 0,
            right_active: 0,
            bottom_active: 0,
            left_size: px(240.0),
            right_size: px(280.0),
            bottom_size: px(200.0),
            resizing: None,
        }
    }

    pub fn set_titlebar(&mut self, view: AnyView) {
        self.titlebar = Some(view);
    }
    pub fn set_titlebar_visible(&mut self, visible: bool) {
        self.titlebar_visible = visible;
    }
    pub fn set_center(&mut self, view: AnyView) {
        self.center = Some(view);
    }
    pub fn set_status_bar(&mut self, view: AnyView) {
        self.status_bar = Some(view);
    }

    pub fn add_left_panel(
        &mut self,
        view: AnyView,
        name: impl Into<String>,
        icon: Option<ui::IconName>,
    ) {
        self.left_panels.push(PanelEntry {
            view,
            name: name.into(),
            icon,
        });
    }
    pub fn add_right_panel(
        &mut self,
        view: AnyView,
        name: impl Into<String>,
        icon: Option<ui::IconName>,
    ) {
        self.right_panels.push(PanelEntry {
            view,
            name: name.into(),
            icon,
        });
    }
    pub fn add_bottom_panel(
        &mut self,
        view: AnyView,
        name: impl Into<String>,
        icon: Option<ui::IconName>,
    ) {
        self.bottom_panels.push(PanelEntry {
            view,
            name: name.into(),
            icon,
        });
    }

    pub fn toggle_left(&mut self, cx: &mut Context<Self>) {
        if self.left_panels.is_empty() {
            return;
        }
        self.center_focused = false;
        self.left_open = !self.left_open;
        cx.notify();
    }
    pub fn toggle_right(&mut self, cx: &mut Context<Self>) {
        if self.right_panels.is_empty() {
            return;
        }
        self.center_focused = false;
        self.right_open = !self.right_open;
        cx.notify();
    }
    pub fn toggle_bottom(&mut self, cx: &mut Context<Self>) {
        if self.bottom_panels.is_empty() {
            return;
        }
        self.center_focused = false;
        self.bottom_open = !self.bottom_open;
        cx.notify();
    }

    pub fn toggle_focus_center(&mut self, cx: &mut Context<Self>) {
        self.center_focused = !self.center_focused;
        cx.notify();
    }

    pub fn is_center_focused(&self) -> bool {
        self.center_focused
    }

    pub fn activate_left(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.left_panels.len() {
            self.left_active = index;
            self.left_open = true;
            self.center_focused = false;
            cx.notify();
        }
    }
    pub fn activate_right(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.right_panels.len() {
            self.right_active = index;
            self.right_open = true;
            self.center_focused = false;
            cx.notify();
        }
    }
    pub fn activate_bottom(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.bottom_panels.len() {
            self.bottom_active = index;
            self.bottom_open = true;
            self.center_focused = false;
            cx.notify();
        }
    }
}

impl Focusable for Workspace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl EventEmitter<()> for Workspace {}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();

        v_flex()
            .size_full()
            .bg(colors.background)
            .text_color(colors.text)
            .when(self.titlebar_visible, |el| {
                el.when_some(self.titlebar.clone(), |el, tb| el.child(tb))
            })
            .child(
                h_flex()
                    .flex_1()
                    .border_t_1()
                    .border_b_1()
                    .border_color(colors.border)
                    .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                        if let Some(ref state) = this.resizing {
                            let old_size = match state.target {
                                ResizeTarget::Left => Some(this.left_size),
                                ResizeTarget::Right => Some(this.right_size),
                                ResizeTarget::Bottom => Some(this.bottom_size),
                            };
                            match state.target {
                                ResizeTarget::Left => {
                                    let new_w = (this.left_size + e.position.x - state.start.x)
                                        .max(px(120.0))
                                        .min(px(500.0));
                                    this.left_size = new_w;
                                }
                                ResizeTarget::Right => {
                                    let new_w = (this.right_size - e.position.x + state.start.x)
                                        .max(px(120.0))
                                        .min(px(500.0));
                                    this.right_size = new_w;
                                }
                                ResizeTarget::Bottom => {
                                    let new_h = (this.bottom_size - e.position.y + state.start.y)
                                        .max(px(100.0))
                                        .min(px(500.0));
                                    this.bottom_size = new_h;
                                }
                            }
                            let new_size = match state.target {
                                ResizeTarget::Left => Some(this.left_size),
                                ResizeTarget::Right => Some(this.right_size),
                                ResizeTarget::Bottom => Some(this.bottom_size),
                            };
                            if old_size != new_size {
                                cx.notify();
                            }
                        }
                    }))
                    .when(self.left_open && !self.center_focused, |el| {
                        let content = self
                            .left_panels
                            .get(self.left_active)
                            .map(|p| p.view.clone());
                        let c = colors.clone();
                        let w = self.left_size;
                        el.child(
                            v_flex()
                                .w(w)
                                .h_full()
                                .relative()
                                .bg(c.panel_background)
                                .border_r_1()
                                .border_color(c.border_variant)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .flex_1()
                                        .overflow_hidden()
                                        .when_some(content, |d, v| d.child(v)),
                                )
                                .child(col_resize_handle(ResizeTarget::Left, true, cx))
                                .with_animation(
                                    "left-panel-in",
                                    Animation::new(Duration::from_millis(150))
                                        .with_easing(ease_out_quint()),
                                    |this, delta| {
                                        this.left(px(-40.0 * (1.0 - delta)))
                                            .opacity(0.4 + 0.6 * delta)
                                    },
                                ),
                        )
                    })
                    .child(
                        v_flex()
                            .flex_1()
                            .h_full()
                            .child(
                                div()
                                    .flex_1()
                                    .bg(colors.background)
                                    .overflow_hidden()
                                    .when_some(self.center.clone(), |d, v| d.child(v)),
                            )
                            .when(self.bottom_open && !self.center_focused, |el| {
                                let content = self
                                    .bottom_panels
                                    .get(self.bottom_active)
                                    .map(|p| p.view.clone());
                                let c = colors.clone();
                                let h = self.bottom_size;
                                el.child(
                                    v_flex()
                                        .h(h)
                                        .w_full()
                                        .relative()
                                        .bg(c.panel_background)
                                        .border_t_1()
                                        .border_color(c.border_variant)
                                        .overflow_hidden()
                                        .child(row_resize_handle(ResizeTarget::Bottom, cx))
                                        .child(
                                            div()
                                                .flex_1()
                                                .overflow_hidden()
                                                .when_some(content, |d, v| d.child(v)),
                                        )
                                        .with_animation(
                                            "bottom-panel-in",
                                            Animation::new(Duration::from_millis(150))
                                                .with_easing(ease_out_quint()),
                                            |this, delta| {
                                                this.bottom(px(-40.0 * (1.0 - delta)))
                                                    .opacity(0.4 + 0.6 * delta)
                                            },
                                        ),
                                )
                            }),
                    )
                    .when(self.right_open && !self.center_focused, |el| {
                        let content = self
                            .right_panels
                            .get(self.right_active)
                            .map(|p| p.view.clone());
                        let c = colors.clone();
                        let w = self.right_size;
                        el.child(
                            v_flex()
                                .w(w)
                                .h_full()
                                .relative()
                                .bg(c.panel_background)
                                .border_l_1()
                                .border_color(c.border_variant)
                                .overflow_hidden()
                                .child(col_resize_handle(ResizeTarget::Right, false, cx))
                                .child(
                                    div()
                                        .flex_1()
                                        .overflow_hidden()
                                        .when_some(content, |d, v| d.child(v)),
                                )
                                .with_animation(
                                    "right-panel-in",
                                    Animation::new(Duration::from_millis(150))
                                        .with_easing(ease_out_quint()),
                                    |this, delta| {
                                        this.right(px(-40.0 * (1.0 - delta)))
                                            .opacity(0.4 + 0.6 * delta)
                                    },
                                ),
                        )
                    }),
            )
            .when_some(self.status_bar.clone(), |el, status_bar| {
                el.child(status_bar)
            })
    }
}

fn col_resize_handle(
    target: ResizeTarget,
    on_right: bool,
    cx: &mut Context<Workspace>,
) -> impl IntoElement {
    let offset = px(-RESIZE_HANDLE / 2.0);
    let handle = div()
        .absolute()
        .top(px(0.0))
        .h_full()
        .w(px(RESIZE_HANDLE))
        .cursor_col_resize()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                this.resizing = Some(ResizeState {
                    target,
                    start: e.position,
                });
                cx.stop_propagation();
            }),
        )
        .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, _| {
            this.resizing = None;
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                this.resizing = None;
                cx.stop_propagation();
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, _| {
                this.resizing = None;
            }),
        );
    if on_right {
        handle.right(offset)
    } else {
        handle.left(offset)
    }
}

fn row_resize_handle(target: ResizeTarget, cx: &mut Context<Workspace>) -> impl IntoElement {
    let offset = px(-RESIZE_HANDLE / 2.0);
    div()
        .absolute()
        .top(offset)
        .left(px(0.0))
        .w_full()
        .h(px(RESIZE_HANDLE))
        .cursor_row_resize()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                this.resizing = Some(ResizeState {
                    target,
                    start: e.position,
                });
                cx.stop_propagation();
            }),
        )
        .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, _| {
            this.resizing = None;
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                this.resizing = None;
                cx.stop_propagation();
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, _| {
                this.resizing = None;
            }),
        )
}
