//! A clock to set a time on in one motion.

use std::rc::Rc;

use ember_core::Time;
use gpui::{
    App, Bounds, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, RenderOnce, Window, div, prelude::*,
};

use super::{Handler, Kind, button};
use crate::scale::{length, px};
use crate::theme::Theme;

const FACE: f32 = 200.;
/// How far from the middle the outer and the inner numbers sit.
const OUTER: f32 = 76.;
const INNER: f32 = 47.;

/// The part of the time the clock is picking.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dial {
    Hour,
    Minute,
}

/// Which times cannot be picked. A to-do cannot be put in the past, and a
/// tracked task cannot be put in the future.
#[derive(Clone, Copy)]
pub struct Bound {
    pub now: Time,
    /// Whether it is the times after now that are out of reach.
    pub latest: bool,
}

impl Bound {
    fn hour(self, hour: i8) -> bool {
        if self.latest {
            hour > self.now.hour()
        } else {
            hour < self.now.hour()
        }
    }

    fn time(self, time: Time) -> bool {
        if self.latest {
            time > self.now
        } else {
            time < self.now
        }
    }
}

/// A time with its hour or minutes replaced.
fn changed(time: Option<Time>, hour: Option<i8>, minute: Option<i8>) -> Time {
    let base =
        time.unwrap_or_else(|| Time::new(12, 0, 0, 0).unwrap_or_default());
    Time::new(
        hour.unwrap_or(base.hour()),
        minute.unwrap_or(base.minute()),
        0,
        0,
    )
    .unwrap_or(base)
}

/// The time the mouse is at on the face, or none if it is out of reach. The
/// hour is on the outer ring (0 to 11) or the inner one (12 to 23).
fn pick(
    face: Bounds<Pixels>,
    at: Point<Pixels>,
    dial: Dial,
    current: Option<Time>,
    bound: Option<Bound>,
) -> Option<Time> {
    let middle = face.center();
    let across = f32::from(at.x - middle.x);
    let down = f32::from(at.y - middle.y);
    let turns = across.atan2(-down).rem_euclid(std::f32::consts::TAU)
        / std::f32::consts::TAU;
    let hours = dial == Dial::Hour;
    let mut time = if hours {
        let inner = across.hypot(down) < length((OUTER + INNER) / 2.);
        let hour = (turns * 12.).round() as i8 % 12;
        changed(current, Some(hour + if inner { 12 } else { 0 }), None)
    } else {
        changed(current, None, Some((turns * 60.).round() as i8 % 60))
    };
    if let Some(bound) = bound {
        let blocked = if hours {
            bound.hour(time.hour())
        } else {
            bound.time(time)
        };
        if blocked {
            return None;
        }
        // Within the current hour, the nearest time that can be picked.
        if hours && bound.time(time) {
            time = changed(Some(time), None, Some(bound.now.minute()));
        }
    }
    Some(time)
}

/// What the clock tells its owner: the time that was picked.
pub type Set = Rc<dyn Fn(Time, &mut App)>;
/// What the clock tells its owner: the part of the time it moved on to.
pub type Move = Rc<dyn Fn(Dial, &mut App)>;

/// What the clock remembers between frames.
#[derive(Default)]
struct Hand {
    /// Whether the hand is being dragged.
    dragging: bool,
    /// Where the face was last drawn, to turn the mouse into a time.
    face: Bounds<Pixels>,
}

/// A clock to set the time on in one motion: drag the hand to the hour, let
/// go, drag it to the minutes. It follows the mouse by itself and says what
/// was picked through `set`.
#[derive(IntoElement)]
pub struct Clock {
    pub theme: Theme,
    pub dial: Dial,
    pub time: Option<Time>,
    /// The times out of reach, which are dimmed and not taken.
    pub bound: Option<Bound>,
    /// A time was picked.
    pub set: Set,
    /// The hour was set, and the minutes are next.
    pub next: Move,
    /// Takes the time away, when that is allowed.
    pub clear: Option<Handler>,
    pub cancel: Handler,
}

impl RenderOnce for Clock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            theme,
            dial,
            time,
            bound,
            set,
            next,
            clear,
            cancel,
        } = self;
        let hand_state =
            window.use_keyed_state("clock-hand", cx, |_, _| Hand::default());
        let radius = FACE / 2.;
        // A mark on the face, `turns` of the way round from the top.
        let spot = |turns: f32, ring: f32, size: f32| {
            let angle = turns * std::f32::consts::TAU;
            div()
                .absolute()
                .left(px(radius + ring * angle.sin() - size / 2.))
                .top(px(radius - ring * angle.cos() - size / 2.))
                .size(px(size))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .text_size(px(12.))
        };
        // Where the hand points, how far out, and what is written at its end.
        let (hand, written) = match (dial, time) {
            (Dial::Hour, Some(time)) => {
                let hour = time.hour();
                let ring = if hour >= 12 { INNER } else { OUTER };
                (Some((f32::from(hour % 12) / 12., ring)), hour.to_string())
            }
            (Dial::Minute, Some(time)) => {
                let minute = time.minute();
                (Some((f32::from(minute) / 60., OUTER)), minute.to_string())
            }
            _ => (None, String::new()),
        };
        // The hour is a number from 0 to 23, the minutes in fives.
        // Each mark, with whether it is a time that has passed.
        let marks: Vec<(f32, f32, String, bool)> = match dial {
            Dial::Hour => (0..24i8)
                .map(|hour| {
                    let ring = if hour >= 12 { INNER } else { OUTER };
                    (
                        f32::from(hour % 12) / 12.,
                        ring,
                        hour.to_string(),
                        bound.is_some_and(|bound| bound.hour(hour)),
                    )
                })
                .collect(),
            Dial::Minute => (0..12)
                .map(|step| {
                    let minute = step * 5;
                    (
                        step as f32 / 12.,
                        OUTER,
                        format!("{minute:02}"),
                        bound.is_some_and(|bound| {
                            time.and_then(|time| {
                                Time::new(time.hour(), minute, 0, 0).ok()
                            })
                            .is_some_and(|at| bound.time(at))
                        }),
                    )
                })
                .collect(),
        };
        let accent = theme.accent;
        let face = div()
            .relative()
            .size(px(FACE))
            .rounded_full()
            .bg(theme.soft)
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, {
                let (hand_state, set) = (hand_state.clone(), set.clone());
                move |event: &MouseDownEvent, _, cx| {
                    let face = hand_state.update(cx, |hand, _| {
                        hand.dragging = true;
                        hand.face
                    });
                    if let Some(time) =
                        pick(face, event.position, dial, time, bound)
                    {
                        set(time, cx);
                    }
                }
            })
            .children(marks.into_iter().map(|(turns, ring, text, passed)| {
                spot(turns, ring, 24.)
                    .text_size(px(if ring == INNER { 11. } else { 13. }))
                    .text_color(if passed { theme.mute } else { theme.fg })
                    .when(passed, |mark| mark.opacity(0.4))
                    .child(text)
            }))
            .child(
                gpui::canvas(
                    {
                        let hand_state = hand_state.clone();
                        move |bounds, _, cx| {
                            hand_state.update(cx, |hand, _| hand.face = bounds)
                        }
                    },
                    move |bounds, _, window, _| {
                        // Dragging goes on, and ends, wherever the mouse is.
                        window.on_mouse_event({
                            let (hand_state, set) =
                                (hand_state.clone(), set.clone());
                            move |event: &MouseMoveEvent, _, _, cx| {
                                let hand = hand_state.read(cx);
                                if event.dragging()
                                    && hand.dragging
                                    && let Some(time) = pick(
                                        hand.face,
                                        event.position,
                                        dial,
                                        time,
                                        bound,
                                    )
                                {
                                    set(time, cx);
                                }
                            }
                        });
                        window.on_mouse_event({
                            let hand_state = hand_state.clone();
                            move |_: &MouseUpEvent, _, _, cx| {
                                let was = hand_state.update(cx, |hand, _| {
                                    std::mem::take(&mut hand.dragging)
                                });
                                // Once the hour is set, the minutes are next.
                                if was && dial == Dial::Hour {
                                    next(Dial::Minute, cx);
                                }
                            }
                        });
                        let Some((turns, ring)) = hand else {
                            return;
                        };
                        let angle = turns * std::f32::consts::TAU;
                        let length = px(ring);
                        let middle = bounds.center();
                        let end = gpui::point(
                            middle.x + length * angle.sin(),
                            middle.y - length * angle.cos(),
                        );
                        let mut line = gpui::PathBuilder::stroke(px(2.));
                        line.move_to(middle);
                        line.line_to(end);
                        if let Ok(path) = line.build() {
                            window.paint_path(path, accent);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(hand.map(|(turns, ring)| {
                spot(turns, ring, 32.)
                    .bg(theme.accent)
                    .text_color(theme.on_accent)
                    .child(written)
            }))
            .child(
                div()
                    .absolute()
                    .left(px(radius - 3.))
                    .top(px(radius - 3.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(theme.accent),
            );
        div()
            .id("clock")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(px(7. * 30. + 16.))
            .p(px(8.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .rounded(px(10.))
            .border_1()
            .border_color(theme.line)
            .bg(theme.bg)
            .text_color(theme.fg)
            .child(face)
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_between()
                    .child(match clear {
                        Some(clear) => button(
                            theme,
                            "no-time",
                            "No time",
                            Kind::Quiet,
                            clear,
                        )
                        .h(px(28.))
                        .px(px(8.))
                        .into_any_element(),
                        None => div().into_any_element(),
                    })
                    .child(
                        div()
                            .id("cancel-time")
                            .h(px(28.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .text_color(theme.danger)
                            .cursor_pointer()
                            .on_click(cancel)
                            .child("Cancel"),
                    ),
            )
    }
}
