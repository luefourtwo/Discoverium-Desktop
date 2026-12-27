use super::*;
use iced::advanced::{
    layout, mouse, overlay, renderer,
    widget::{operation, tree, Operation, Tree},
    Clipboard, Layout, Shell, Widget,
};
use iced::{Event, Padding, Rectangle, Renderer, Size, Vector};

pub(crate) struct Button<'a> {
    inner: button_style::Button<'a, Message>,
    focus_color: Color,
    focus_radius: f32,
    action: Option<Message>,
}

impl<'a> Button<'a> {
    pub fn new(s: &State, content: impl Into<Element<'a, Message>>) -> Self {
        Self {
            inner: iced::widget::button(content),
            focus_color: focus_color(s),
            focus_radius: look::button_radius(s.look.style),
            action: None,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.inner = self.inner.width(width);
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.inner = self.inner.height(height);
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.inner = self.inner.padding(padding);
        self
    }

    pub fn style(
        mut self,
        style: impl Fn(&Theme, button_style::Status) -> button_style::Style + 'a,
    ) -> Self {
        self.inner = self.inner.style(style);
        self
    }

    pub fn focus_radius(mut self, radius: f32) -> Self {
        self.focus_radius = radius;
        self
    }

    pub fn on_press(self, message: Message) -> Self {
        self.on_press_maybe(Some(message))
    }

    pub fn on_press_maybe(mut self, message: Option<Message>) -> Self {
        self.inner = self.inner.on_press_maybe(message.clone());
        self.action = message;
        self
    }
}

impl<'a> From<Button<'a>> for Element<'a, Message> {
    fn from(button: Button<'a>) -> Self {
        let inner = button.inner.into();
        match button.action {
            Some(action) => Element::new(FocusControl {
                inner,
                ink: button.focus_color,
                radius: button.focus_radius,
                passive: false,
                activate: Some(action),
                previous: None,
                next: None,
            }),
            _ => inner,
        }
    }
}

pub(super) fn focus_color(s: &State) -> Color {
    color(match s.look.style.key {
        "material" => &s.look.roles.primary,
        "redmond" => s.look.palette.text,
        _ => &s.look.accent_text,
    })
}

pub(super) fn focusable<'a>(
    inner: Element<'a, Message>,
    ink: Color,
    action: Message,
) -> Element<'a, Message> {
    Element::new(FocusControl {
        inner,
        ink,
        radius: 6.0,
        passive: false,
        activate: Some(action),
        previous: None,
        next: None,
    })
}

pub(super) fn step_control<'a>(
    inner: Element<'a, Message>,
    ink: Color,
    previous: Option<Message>,
    next: Option<Message>,
) -> Element<'a, Message> {
    step_control_with_radius(inner, ink, 6.0, previous, next)
}

pub(super) fn step_control_with_radius<'a>(
    inner: Element<'a, Message>,
    ink: Color,
    radius: f32,
    previous: Option<Message>,
    next: Option<Message>,
) -> Element<'a, Message> {
    Element::new(FocusControl {
        inner,
        ink,
        radius,
        passive: false,
        activate: None,
        previous,
        next,
    })
}

pub(super) fn preview<'a>(inner: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(FocusControl {
        inner: inner.into(),
        ink: Color::TRANSPARENT,
        radius: 0.0,
        passive: true,
        activate: None,
        previous: None,
        next: None,
    })
}

struct FocusControl<'a> {
    inner: Element<'a, Message>,
    ink: Color,
    radius: f32,
    passive: bool,
    activate: Option<Message>,
    previous: Option<Message>,
    next: Option<Message>,
}

#[derive(Default)]
struct Focus(bool);

impl operation::Focusable for Focus {
    fn is_focused(&self) -> bool {
        self.0
    }
    fn focus(&mut self) {
        self.0 = true;
    }
    fn unfocus(&mut self) {
        self.0 = false;
    }
}

impl Widget<Message, Theme, Renderer> for FocusControl<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Focus::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inner)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.children[0].diff(&self.inner);
    }
    fn size(&self) -> Size<Length> {
        self.inner.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.inner.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.inner
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.passive {
            return;
        }
        operation.focusable(None, layout.bounds(), tree.state.downcast_mut::<Focus>());
        self.inner
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.passive {
            return;
        }
        use iced::keyboard::{key::Named, Event as KeyEvent, Key};
        let focus = tree.state.downcast_mut::<Focus>();
        if focus.0 {
            match event {
                Event::Keyboard(KeyEvent::KeyPressed {
                    key: Key::Named(key),
                    ..
                }) => {
                    let action = match key {
                        Named::Enter | Named::Space => &self.activate,
                        Named::ArrowLeft | Named::ArrowUp => &self.previous,
                        Named::ArrowRight | Named::ArrowDown => &self.next,
                        _ => &None,
                    };
                    if let Some(action) = action {
                        shell.publish(action.clone());
                        shell.capture_event();
                        return;
                    }
                }
                Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Window(iced::window::Event::Unfocused) => {
                    focus.0 = false;
                    shell.request_redraw();
                }
                _ => {}
            }
        }
        self.inner.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        self.inner.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            if self.passive {
                mouse::Cursor::Unavailable
            } else {
                cursor
            },
            viewport,
        );
        if tree.state.downcast_ref::<Focus>().0 && viewport.intersects(&layout.bounds()) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: layout.bounds(),
                    border: border::rounded(self.radius).width(2).color(self.ink),
                    ..Default::default()
                },
                Color::TRANSPARENT,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.passive {
            return mouse::Interaction::None;
        }
        self.inner.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        if self.passive {
            return None;
        }
        self.inner.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

pub(super) fn traverse_focus(reverse: bool) -> Task<Message> {
    let focus = if reverse {
        iced::widget::operation::focus_previous()
    } else {
        iced::widget::operation::focus_next()
    };
    focus.chain(iced::advanced::widget::operate(FindFocused::default()))
}

pub(crate) struct Checkbox<'a> {
    pub(super) inner: iced::widget::Checkbox<'a, Message>,
    focus_color: Color,
    action: Option<Message>,
    checked: bool,
}

impl<'a> Checkbox<'a> {
    pub(super) fn new(
        s: &State,
        checked: bool,
        inner: iced::widget::Checkbox<'a, Message>,
    ) -> Self {
        Self {
            inner,
            focus_color: focus_color(s),
            action: None,
            checked,
        }
    }

    pub(crate) fn width(mut self, width: impl Into<Length>) -> Self {
        self.inner = self.inner.width(width);
        self
    }

    pub(crate) fn label(mut self, label: impl text_widget::IntoFragment<'a>) -> Self {
        self.inner = self.inner.label(label);
        self
    }

    pub(crate) fn on_toggle(self, change: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_toggle_maybe(Some(change))
    }

    pub(crate) fn on_toggle_maybe(mut self, change: Option<impl Fn(bool) -> Message + 'a>) -> Self {
        self.action = change.as_ref().map(|change| change(!self.checked));
        self.inner = self.inner.on_toggle_maybe(change);
        self
    }
}

impl<'a> From<Checkbox<'a>> for Element<'a, Message> {
    fn from(checkbox: Checkbox<'a>) -> Self {
        let inner = checkbox.inner.into();
        match checkbox.action {
            Some(action) => focusable(inner, checkbox.focus_color, action),
            _ => inner,
        }
    }
}

#[derive(Clone, Copy)]
struct ScrollViewport {
    index: usize,
    bounds: Rectangle,
    content: Rectangle,
    translation: Vector,
}

#[derive(Default)]
struct FindFocused {
    count: usize,
    pending: Option<ScrollViewport>,
    ancestors: Vec<ScrollViewport>,
    adjustments: Vec<(usize, Vector)>,
}

impl Operation<Message> for FindFocused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        let viewport = self.pending.take();
        self.ancestors.extend(viewport);
        operate(self);
        if viewport.is_some() {
            self.ancestors.pop();
        }
    }

    fn scrollable(
        &mut self,
        _: Option<&iced::widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.pending = Some(ScrollViewport {
            index: self.count,
            bounds,
            content,
            translation,
        });
        self.count += 1;
    }

    fn focusable(
        &mut self,
        _: Option<&iced::widget::Id>,
        mut target: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if !state.is_focused() {
            return;
        }
        for view in self.ancestors.iter().rev() {
            let shift = |start: f32, size: f32, edge: f32, span: f32, max: f32, offset: f32| {
                let visible = start - offset;
                let delta = if visible < edge || size > span {
                    visible - edge
                } else {
                    (visible + size - edge - span).max(0.0)
                };
                (offset + delta).clamp(0.0, max.max(0.0)) - offset
            };
            let delta = Vector::new(
                shift(
                    target.x,
                    target.width,
                    view.bounds.x,
                    view.bounds.width,
                    view.content.width - view.bounds.width,
                    view.translation.x,
                ),
                shift(
                    target.y,
                    target.height,
                    view.bounds.y,
                    view.bounds.height,
                    view.content.height - view.bounds.height,
                    view.translation.y,
                ),
            );
            target.x -= view.translation.x + delta.x;
            target.y -= view.translation.y + delta.y;
            if delta != Vector::ZERO {
                self.adjustments.push((view.index, delta));
            }
        }
    }

    fn finish(&self) -> operation::Outcome<Message> {
        if self.adjustments.is_empty() {
            operation::Outcome::None
        } else {
            operation::Outcome::Chain(Box::new(RevealFocused {
                index: 0,
                adjustments: self.adjustments.clone(),
            }))
        }
    }
}

struct RevealFocused {
    index: usize,
    adjustments: Vec<(usize, Vector)>,
}

impl Operation<Message> for RevealFocused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _: Option<&iced::widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        _: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if let Some((_, delta)) = self
            .adjustments
            .iter()
            .find(|(index, _)| *index == self.index)
        {
            state.scroll_by(
                scrollable::AbsoluteOffset {
                    x: delta.x,
                    y: delta.y,
                },
                bounds,
                content,
            );
        }
        self.index += 1;
    }
}
