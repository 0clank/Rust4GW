//! The map in the window: the ground, the way of the party and the foes that were seen.

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ContentMask, Context, Div, FillOptions, FillRule, PathBuilder,
    PathStyle, Pixels, Point, Role, TextAlign, TextRun, Window, canvas, div, point, prelude::*, px,
    quad, rgb, rgba, size,
};
use gw_core::Position;
use gw_data::maps;
use gw_record::Side;

use crate::deaths::{Story, Strike};
use crate::landscape::{Kind, Landscape, Layer};
use crate::lookout::{Foe, Seen};
use crate::replay::{MemberNow, Moment, Replay};
use crate::steps::Route;
use crate::style::{self, Look, button, pane, pane_head, small};
use crate::view::HubView;

/// So much of the map is shown around the player, in units of the game.
const AROUND: f32 = 11_000.;
/// And around those who died.
const CLOSE: f32 = 3_200.;
/// How wide the line around the ground is, at least and at most.
const EDGE: (f32, f32) = (0.8, 1.8);
const FOE: u32 = 0xff8f79;
const KILLED: u32 = 0xb3aac6;
const HERO: u32 = 0xe9e4f2;
/// Spirits, minions, NPCs and animals.
const OTHER: u32 = 0x7fb2e8;

/// What lies on the ground.
#[derive(Clone)]
enum Shown {
    Run(Box<Seen>),
    /// Where the bot will go.
    Route(Vec<Position>),
    /// Out of a recording, with the whole way. The health of foes is only shown from close by.
    Replay {
        moment: Box<Moment>,
        way: Vec<Position>,
        is_close: bool,
    },
    /// Out of a recording, the moment when somebody died.
    Death {
        /// Without the player and the heroes.
        foes: Vec<Foe>,
        party: Vec<MemberNow>,
        strike: Option<Strike>,
    },
}

impl HubView {
    /// The map of the selected client, while a bot plays and after that.
    pub fn run_map(&self, cx: &Context<Self>) -> Div {
        let Some(client) = self.hub.client() else {
            return pane();
        };
        let map = &client.map;
        let (ground, seen) = (map.ground.clone(), map.seen.clone());
        let why_not = match (&map.problem, &seen, &ground) {
            (Some(problem), ..) => Some(format!("The map cannot be shown: {problem}")),
            (_, None, _) => Some("Shows up as soon as the character is on a map.".to_owned()),
            (_, _, None) => Some("The ground of this map is not known yet.".to_owned()),
            _ => None,
        };
        let name = seen.as_ref().and_then(|seen| maps::display_name(seen.map));
        let (label, about) = match self.whole_map {
            true => ("Around the player", "Shows the whole map"),
            false => ("Whole map", "Shows what is around the player"),
        };
        let zoom = button("zoom", label, Look::Quiet, why_not.is_none())
            .aria_description(about)
            .on_click(Self::on_view(cx, |this| this.whole_map ^= true));
        let head = pane_head("Map")
            .child(
                small(name.unwrap_or_default())
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            .when(self.is_wide, |head| {
                head.child(legend(FOE, "Foe"))
                    .child(legend(KILLED, "Killed"))
                    .child(legend(HERO, "Hero"))
            })
            .child(zoom);
        let shown = ground.zip(seen).map(|(ground, seen)| {
            let said = said(name.unwrap_or("this map"), &seen);
            let around = (!self.whole_map).then_some((seen.player, AROUND));
            draw(ground, Shown::Run(Box::new(seen)), around, said)
        });
        pane().child(head).child(field(shown, why_not))
    }

    /// The way that the selected bot will go. `None` if its file does not say it.
    pub fn route_map(&self) -> Option<Div> {
        let (Route { map, points }, ground) = self.hub.route()?;
        let (map, points, ground) = (*map, points.clone(), ground.clone());
        let name = maps::display_name(map).unwrap_or("The map of this bot");
        let said = format!("The way of this bot through {name}");
        let shown = draw(ground, Shown::Route(points), None, said);
        let head = pane_head("Its way").child(small(name).flex_1().min_w_0().truncate());
        Some(pane().child(head).child(field(Some(shown), None)))
    }

    /// A recording at this moment. `None` while it is read.
    pub fn replay_map(&self, replay: Option<&Replay>, now: Instant, cx: &Context<Self>) -> Div {
        let moment = self.hub.moment(now);
        let moment = moment.map(|(moment, ground)| (moment, ground.cloned()));
        let (why_not, note) = match (replay, &moment) {
            (None, _) => (Some("Reading the recording..."), None),
            (_, None) => (Some("Nobody was on a map."), None),
            (_, Some((_, None))) => (Some("Drawing the map..."), None),
            (_, Some((_, Some(ground)))) => {
                let note = "The ground of this map is not known";
                (None, ground.is_unknown.then_some(note))
            }
        };
        let label = if self.whole_map {
            "Around the player"
        } else {
            "Whole map"
        };
        let zoom = button("replay-zoom", label, Look::Quiet, why_not.is_none())
            .on_click(Self::on_replay(cx, |this| this.whole_map ^= true));
        let head = pane_head("Map")
            .child(
                small(note.unwrap_or_default())
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            .when(!self.is_narrow, |head| {
                head.child(legend(FOE, "Foe"))
                    .child(legend(KILLED, "Killed"))
                    .child(legend(HERO, "Party"))
                    .child(legend(OTHER, "Others"))
            })
            .child(zoom);
        let shown = moment.and_then(|(moment, ground)| Some((moment, ground?)));
        let shown = shown.zip(replay).map(|((moment, ground), replay)| {
            let name = maps::display_name(moment.seen.map).unwrap_or("this map");
            let said = said(name, &moment.seen);
            let around = (!self.whole_map).then_some((moment.seen.player, AROUND));
            let scene = self.hub.playback().map(|it| replay.scene_at(it.at(now)));
            let scene = scene.and_then(|place| replay.scenes.get(place));
            let shown = Shown::Replay {
                moment: Box::new(moment),
                way: scene.map(|it| it.way().collect()).unwrap_or_default(),
                is_close: around.is_some(),
            };
            draw(ground.picture, shown, around, said)
        });
        let why_not = why_not.map(str::to_owned);
        div()
            .flex()
            .flex_col()
            .child(head)
            .child(field(shown, why_not))
    }
}

impl HubView {
    /// Where everybody stood when somebody died.
    pub fn death_map(&self, replay: &Replay, story: &Story) -> Div {
        let ground = self.hub.moment(Instant::now());
        let ground = ground.and_then(|(_, ground)| ground.map(|it| it.picture.clone()));
        let Some((moment, ground)) = replay.at(story.to).zip(ground) else {
            return field(None, Some("Drawing the map...".into()));
        };
        let dead = moment.members.iter();
        let dead = dead.filter(|it| story.dead.contains(&it.number));
        let dead: Vec<_> = dead.filter_map(|it| it.at).collect();
        let count = dead.len().max(1) as f32;
        let middle = Position::new(
            dead.iter().map(|at| at.x).sum::<f32>() / count,
            dead.iter().map(|at| at.y).sum::<f32>() / count,
        );
        let middle = match &story.strike {
            Some(strike) => strike.at,
            None if dead.is_empty() => moment.seen.player,
            None => middle,
        };
        let said = format!("The map of this moment: {}", story.title);
        let shown = Shown::Death {
            foes: moment.seen.foes,
            party: moment.members,
            strike: story.strike.clone(),
        };
        field(Some(draw(ground, shown, Some((middle, CLOSE)), said)), None)
    }
}

fn field(shown: Option<AnyElement>, why_not: Option<String>) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(style::MAP))
        .children(shown)
        .children(why_not.map(|why| small(why).p_3()))
}

fn legend(color: u32, name: &'static str) -> Div {
    let dot = div().size(px(7.)).rounded_full().bg(rgb(color));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .child(dot)
        .child(small(name))
}

/// For those who cannot see the map.
fn said(name: &str, seen: &Seen) -> String {
    let alive = seen.foes.iter().filter(|foe| !foe.is_dead).count();
    format!(
        "{name}: {} foes killed, {alive} others in sight or seen before",
        seen.killed()
    )
}

fn draw(
    ground: Arc<Landscape>,
    shown: Shown,
    around: Option<(Position, f32)>,
    said: String,
) -> AnyElement {
    let drawn = canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            let whole = lay(&ground, bounds, around);
            // From far away the small islands would be nothing but line
            let edge = f32::from(whole.size.width) / ground.size().0 * 25.;
            let edge = edge.clamp(EDGE.0, EDGE.1);
            let at = |place: Position| {
                let (right, down) = ground.place(place);
                whole.origin + point(whole.size.width * right, whole.size.height * down)
            };
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for layer in &ground.layers {
                    paint_layer(layer, bounds, edge, at, window);
                }
                match &shown {
                    Shown::Run(seen) => paint_run(seen, at, window),
                    Shown::Route(points) => paint_route(points, at, window),
                    Shown::Death {
                        foes,
                        party,
                        strike,
                    } => {
                        let unit = f32::from(whole.size.width) / ground.size().0;
                        paint_death(foes, party, strike.as_ref(), unit, at, window, cx);
                    }
                    Shown::Replay {
                        moment,
                        way,
                        is_close,
                    } => {
                        line(way.iter().map(|it| at(*it)), 2., HERO << 8 | 0x50, window);
                        for (place, side) in &moment.others {
                            let wide = if *side == Side::Animal { 4. } else { 5. };
                            dot(at(*place), wide, OTHER, 1., window);
                        }
                        if let Some(target) = moment.target {
                            ring(at(target), 17., window);
                        }
                        paint_run(&moment.seen, at, window);
                        for (place, health) in moment.wounded.iter().filter(|_| *is_close) {
                            health_bar(at(*place), *health, window);
                        }
                    }
                }
            });
        },
    );
    div()
        .id("map")
        .role(Role::Image)
        .aria_label(said)
        .size_full()
        .child(drawn.size_full())
        .into_any_element()
}

/// Where the whole picture has to be, so that all of it is in these bounds, or the part around a place.
fn lay(
    ground: &Landscape,
    bounds: Bounds<Pixels>,
    around: Option<(Position, f32)>,
) -> Bounds<Pixels> {
    let (width, height) = ground.size();
    let (wide, high) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let all = (wide / width).min(high / height);
    let scale = match around {
        Some((_, units)) => (wide.max(high) / units).max(all),
        None => all,
    };
    let (picture_wide, picture_high) = (width * scale, height * scale);
    let place = around.map(|(it, _)| ground.place(it));
    let shift = |room: f32, picture: f32, place: Option<f32>| match place {
        // Nothing beside the picture is shown as long as there is enough of it
        Some(place) if picture > room => (room / 2. - picture * place).clamp(room - picture, 0.),
        _ => (room - picture) / 2.,
    };
    let left = shift(wide, picture_wide, place.map(|(right, _)| right));
    let up = shift(high, picture_high, place.map(|(_, down)| down));
    Bounds {
        origin: bounds.origin + point(px(left), px(up)),
        size: size(px(picture_wide), px(picture_high)),
    }
}

/// The ground in one colour, and a line where it ends.
fn paint_layer(
    layer: &Layer,
    bounds: Bounds<Pixels>,
    wide: f32,
    at: impl Fn(Position) -> Point<Pixels>,
    window: &mut Window,
) {
    let (inside, edge) = match layer.kind {
        Kind::Beyond => (style::BEYOND, style::BEYOND),
        Kind::Ground => style::GROUND,
        Kind::Upper => style::UPPER,
    };
    // Pieces lie on each other at their sides, and must not cancel each other out there
    let mut ground = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
        fill_rule: FillRule::NonZero,
    }));
    for piece in &layer.pieces {
        let corners = piece.map(&at);
        if is_seen(&corners, bounds) {
            ground.add_polygon(&corners, true);
        }
    }
    if let Ok(ground) = ground.build() {
        window.paint_path(ground, rgb(inside));
    }
    let mut edges = PathBuilder::stroke(px(wide));
    for line in &layer.edges {
        let line: Vec<_> = line.iter().map(|it| at(*it)).collect();
        if is_seen(&line, bounds) {
            edges.add_polygon(&line, false);
        }
    }
    if let Ok(edges) = edges.build() {
        window.paint_path(edges, rgb(edge));
    }
}

/// Whether something between these points can be within the bounds.
fn is_seen(points: &[Point<Pixels>], bounds: Bounds<Pixels>) -> bool {
    let (from, to) = (bounds.origin, bounds.bottom_right());
    let any = |is: &dyn Fn(&Point<Pixels>) -> bool| points.iter().any(is);
    any(&|it| it.x >= from.x)
        && any(&|it| it.x <= to.x)
        && any(&|it| it.y >= from.y)
        && any(&|it| it.y <= to.y)
}

fn dot(at: Point<Pixels>, wide: f32, color: u32, line: f32, window: &mut Window) {
    let bounds = Bounds::centered_at(at, size(px(wide), px(wide)));
    let dark = rgb(style::MAP);
    window.paint_quad(quad(
        bounds,
        px(wide / 2.),
        rgb(color),
        px(line),
        dark,
        Default::default(),
    ));
}

fn ring(at: Point<Pixels>, wide: f32, window: &mut Window) {
    window.paint_quad(quad(
        Bounds::centered_at(at, size(px(wide), px(wide))),
        px(wide / 2.),
        gpui::transparent_black(),
        px(1.5),
        rgb(style::ELITE),
        Default::default(),
    ));
}

/// Above a foe that has lost some.
fn health_bar(at: Point<Pixels>, percent: u8, window: &mut Window) {
    const WIDE: f32 = 20.;
    let left = at + point(px(-WIDE / 2.), px(-12.));
    let part = WIDE * f32::from(percent.min(100)) / 100.;
    let mut bar = |wide: f32, color: u32| {
        let bounds = Bounds {
            origin: left,
            size: size(px(wide), px(3.)),
        };
        window.paint_quad(gpui::fill(bounds, rgb(color)));
    };
    bar(WIDE, style::MAP);
    bar(part, FOE);
}

fn line(points: impl Iterator<Item = Point<Pixels>>, wide: f32, color: u32, window: &mut Window) {
    let mut path = PathBuilder::stroke(px(wide));
    let mut count = 0;
    for at in points {
        match count {
            0 => path.move_to(at),
            _ => path.line_to(at),
        }
        count += 1;
    }
    if count > 1
        && let Ok(path) = path.build()
    {
        window.paint_path(path, rgba(color));
    }
}

fn paint_run(seen: &Seen, at: impl Fn(Position) -> Point<Pixels>, window: &mut Window) {
    let way = || seen.way.iter().chain([&seen.player]).map(|it| at(*it));
    line(way(), 4., style::MAP << 8 | 0x90, window);
    line(way(), 2., style::ACCENT << 8 | 0xff, window);
    // Living ones above the others
    let (dead, alive): (Vec<&Foe>, Vec<&Foe>) = seen.foes.iter().partition(|foe| foe.is_dead);
    for foe in dead {
        dot(at(foe.at), 4., KILLED, 0., window);
    }
    for foe in alive {
        let wide = if foe.is_boss { 11. } else { 7. };
        dot(at(foe.at), wide, FOE, 1., window);
    }
    for hero in &seen.party {
        dot(at(*hero), 6., HERO, 1., window);
    }
    let player = at(seen.player);
    // The game counts up to the north, and the window down
    let (east, south) = (seen.looks.0, -seen.looks.1);
    let corner = |ahead: f32, aside: f32| {
        player
            + point(
                px(ahead * east - aside * south),
                px(ahead * south + aside * east),
            )
    };
    let mut nose = PathBuilder::fill();
    nose.move_to(corner(13., 0.));
    nose.line_to(corner(4., 5.));
    nose.line_to(corner(4., -5.));
    nose.close();
    if let Ok(nose) = nose.build() {
        window.paint_path(nose, rgb(style::ACCENT));
    }
    dot(player, 13., style::ACCENT, 2., window);
}

/// Hollow ones are dead. `unit` is how wide one unit of the game is on the screen.
fn paint_death(
    foes: &[Foe],
    party: &[MemberNow],
    strike: Option<&Strike>,
    unit: f32,
    at: impl Fn(Position) -> Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(strike) = strike {
        let (middle, reach) = (at(strike.at), strike.reach * unit);
        let around = |angle: usize| {
            let (up, right) = (angle as f32 * std::f32::consts::TAU / 48.).sin_cos();
            middle + point(px(reach * right), px(reach * up))
        };
        let circle: Vec<_> = (0..48).map(around).collect();
        let mut inside = PathBuilder::fill();
        inside.add_polygon(&circle, true);
        if let Ok(inside) = inside.build() {
            window.paint_path(inside, rgba(FOE << 8 | 0x40));
        }
        let mut edge = PathBuilder::stroke(px(1.5)).dash_array(&[px(5.), px(4.)]);
        edge.add_polygon(&circle, true);
        if let Ok(edge) = edge.build() {
            window.paint_path(edge, rgb(FOE));
        }
    }
    for foe in foes.iter().filter(|foe| foe.is_dead) {
        dot(at(foe.at), 5., KILLED, 0., window);
    }
    let of = |is_dead: bool| party.iter().filter(move |it| it.is_dead == is_dead);
    for spot in of(true).filter_map(|it| it.at) {
        hollow(at(spot), window);
    }
    for foe in foes.iter().filter(|foe| !foe.is_dead) {
        let wide = if foe.is_boss { 14. } else { 11. };
        dot(at(foe.at), wide, FOE, 2., window);
    }
    for spot in of(false).filter_map(|it| it.at) {
        dot(at(spot), 14., style::ACCENT, 2., window);
    }
    if let Some(strike) = strike {
        let beside = at(strike.at) + point(px(strike.reach * unit + 8.), px(-17.));
        let hits = format!("hits {} of you at once", strike.on);
        words(strike.name.clone(), beside, FOE, window, cx);
        words(
            hits,
            beside + point(px(0.), px(17.)),
            style::TEXT,
            window,
            cx,
        );
    }
}

/// Somebody of the party who is dead.
fn hollow(at: Point<Pixels>, window: &mut Window) {
    window.paint_quad(quad(
        Bounds::centered_at(at, size(px(14.), px(14.))),
        px(7.),
        rgb(style::MAP),
        px(2.),
        rgb(FOE),
        Default::default(),
    ));
}

/// On the map, with something dark behind them. They stay on it.
fn words(text: String, at: Point<Pixels>, color: u32, window: &mut Window, cx: &mut App) {
    let run = TextRun {
        len: text.len(),
        font: window.text_style().font(),
        color: rgb(color).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let high = px(17.);
    let line = window
        .text_system()
        .shape_line(text.into(), px(13.), &[run], None);
    let right = window.content_mask().bounds.right() - px(8.);
    let at = point(at.x.min(right - line.width), at.y);
    let behind = Bounds {
        origin: at - point(px(4.), px(0.)),
        size: size(line.width + px(8.), high),
    };
    window.paint_quad(gpui::fill(behind, rgba(style::MAP << 8 | 0xb0)));
    let _ = line.paint(at, high, TextAlign::Left, None, window, cx);
}

fn paint_route(points: &[Position], at: impl Fn(Position) -> Point<Pixels>, window: &mut Window) {
    line(
        points.iter().map(|it| at(*it)),
        2.,
        style::ACCENT << 8 | 0xb0,
        window,
    );
    for point in points {
        dot(at(*point), 5., HERO, 1., window);
    }
    if let (Some(first), Some(last)) = (points.first(), points.last()) {
        dot(at(*first), 12., style::ACCENT, 2., window);
        dot(at(*last), 12., FOE, 2., window);
    }
}
