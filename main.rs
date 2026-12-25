//! COMMAND FRONTLINE: phần hiển thị và điều khiển (Bevy). Luật chơi nằm ở `sim.rs`.

mod sim;

use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::{Difficulty, Game, Kind, Pos, Team};

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Menu,
    Playing,
    Paused,
    Over,
}

#[derive(Resource)]
struct Session {
    game: Game,
    phase: Phase,
    selected: HashSet<u32>,
    drag_start: Option<Vec2>,
    /// Vệt đạn còn lại: (từ, đến, phe, thời gian sống).
    tracers: Vec<(Vec3, Vec3, Team, f32)>,
}

#[derive(Resource, Default)]
struct UnitViews(HashMap<u32, Entity>);

#[derive(Resource)]
struct Visuals {
    soldier: Handle<Mesh>,
    tank: Handle<Mesh>,
    turret: Handle<Mesh>,
    team: [Handle<StandardMaterial>; 2],
}

#[derive(Component)]
struct HudText;

#[derive(Component)]
struct CenterText;

#[derive(Component)]
struct SelectionBox;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "COMMAND FRONTLINE".into(),
                resolution: (1280, 720).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(Session {
            game: Game::new(Difficulty::Normal),
            phase: Phase::Menu,
            selected: HashSet::new(),
            drag_start: None,
            tracers: Vec::new(),
        })
        .init_resource::<UnitViews>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                flow_input,
                update_camera,
                mouse_input,
                buy_input,
                simulate,
                sync_units,
                draw_overlays,
                update_ui,
            )
                .chain(),
        )
        .run();
}

fn world(p: Pos, y: f32) -> Vec3 {
    Vec3::new(p[0], y, p[1])
}

fn team_color(team: Team) -> Color {
    match team {
        Team::Player => Color::srgb(0.1, 0.4, 1.0),
        Team::Enemy => Color::srgb(0.9, 0.15, 0.12),
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 30.0, 32.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 12000.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, -0.5, 0.0)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(58.0, 58.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.2, 0.3, 0.22))),
    ));

    let team = [Team::Player, Team::Enemy].map(|t| materials.add(team_color(t)));
    let base_mesh = meshes.add(Cuboid::new(5.0, 2.0, 5.0));
    for t in [Team::Player, Team::Enemy] {
        commands.spawn((
            Mesh3d(base_mesh.clone()),
            MeshMaterial3d(team[t.index()].clone()),
            Transform::from_translation(world(t.base_pos(), 1.0)),
        ));
    }
    commands.insert_resource(Visuals {
        soldier: meshes.add(Capsule3d::new(0.35, 0.7)),
        tank: meshes.add(Cuboid::new(1.2, 0.7, 1.5)),
        turret: meshes.add(Cuboid::new(0.6, 0.45, 0.9)),
        team,
    });

    let font = TextFont {
        font_size: 18.0,
        ..default()
    };
    commands.spawn((
        Text::new(""),
        font.clone(),
        HudText,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            top: Val::Px(10.0),
            ..default()
        },
    ));
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 26.0,
            ..default()
        },
        TextLayout::new_with_justify(Justify::Center),
        CenterText,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            top: Val::Percent(28.0),
            ..default()
        },
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            border: UiRect::all(Val::Px(1.0)),
            display: Display::None,
            ..default()
        },
        BorderColor::all(Color::WHITE),
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1)),
        SelectionBox,
    ));
}

/// Menu, tạm dừng, chơi lại.
fn flow_input(keys: Res<ButtonInput<KeyCode>>, mut s: ResMut<Session>) {
    match s.phase {
        Phase::Menu => {
            let choice = [
                (KeyCode::Digit1, Difficulty::Easy),
                (KeyCode::Digit2, Difficulty::Normal),
                (KeyCode::Digit3, Difficulty::Hard),
            ]
            .into_iter()
            .find(|(key, _)| keys.just_pressed(*key));
            if let Some((_, difficulty)) = choice {
                s.game = Game::new(difficulty);
                s.selected.clear();
                s.tracers.clear();
                s.drag_start = None;
                s.phase = Phase::Playing;
            }
        }
        Phase::Playing => {
            if keys.just_pressed(KeyCode::KeyP) {
                s.phase = Phase::Paused;
                s.drag_start = None;
            } else if keys.just_pressed(KeyCode::Escape) {
                s.selected.clear();
            }
        }
        Phase::Paused => {
            if keys.just_pressed(KeyCode::KeyP) {
                s.phase = Phase::Playing;
            } else if keys.just_pressed(KeyCode::KeyR) {
                s.phase = Phase::Menu;
            }
        }
        Phase::Over => {
            if keys.just_pressed(KeyCode::KeyR) {
                s.phase = Phase::Menu;
            }
        }
    }
}

fn update_camera(
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
) {
    let mut movement = Vec3::ZERO;
    for (a, b, dir) in [
        (KeyCode::KeyW, KeyCode::ArrowUp, Vec3::NEG_Z),
        (KeyCode::KeyS, KeyCode::ArrowDown, Vec3::Z),
        (KeyCode::KeyA, KeyCode::ArrowLeft, Vec3::NEG_X),
        (KeyCode::KeyD, KeyCode::ArrowRight, Vec3::X),
    ] {
        if keys.pressed(a) || keys.pressed(b) {
            movement += dir;
        }
    }
    let mut pos = camera.translation + movement.normalize_or_zero() * 20.0 * time.delta_secs();

    // Cuộn để phóng to / thu nhỏ dọc theo hướng nhìn.
    if scroll.delta.y != 0.0 {
        let zoomed = pos + camera.forward() * scroll.delta.y.signum() * 1.2;
        if (14.0..=50.0).contains(&zoomed.y) {
            pos = zoomed;
        }
    }
    pos.x = pos.x.clamp(-28.0, 28.0);
    pos.z = pos.z.clamp(-10.0, 55.0);
    camera.translation = pos;
}

/// Chuột trái: chọn một quân hoặc kéo khung. Chuột phải: ra lệnh.
fn mouse_input(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut s: ResMut<Session>,
    mut boxes: Single<&mut Node, With<SelectionBox>>,
) {
    let (camera, camera_tf) = *camera;
    let cursor = window.cursor_position();

    if s.phase == Phase::Playing {
        if let Some(cursor) = cursor {
            if buttons.just_pressed(MouseButton::Left) {
                s.drag_start = Some(cursor);
            }
            if buttons.just_pressed(MouseButton::Right) {
                if let Ok(ray) = camera.viewport_to_world(camera_tf, cursor) {
                    let ground = InfinitePlane3d::new(Vec3::Y);
                    if let Some(distance) = ray.intersect_plane(Vec3::ZERO, ground) {
                        let hit = ray.get_point(distance);
                        let ids: Vec<u32> = s.selected.iter().copied().collect();
                        s.game.command(&ids, [hit.x, hit.z]);
                    }
                }
            }
        }

        if buttons.just_released(MouseButton::Left) {
            if let (Some(start), Some(end)) = (s.drag_start.take(), cursor) {
                let add = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                if !add {
                    s.selected.clear();
                }
                let on_screen: Vec<(u32, Vec2)> = s
                    .game
                    .units
                    .iter()
                    .filter(|u| u.team == Team::Player)
                    .filter_map(|u| {
                        camera
                            .world_to_viewport(camera_tf, world(u.pos, 0.7))
                            .ok()
                            .map(|v| (u.id, v))
                    })
                    .collect();
                if start.distance(end) < 6.0 {
                    let nearest = on_screen
                        .iter()
                        .filter(|(_, v)| v.distance(end) < 30.0)
                        .min_by(|a, b| a.1.distance(end).total_cmp(&b.1.distance(end)));
                    if let Some((id, _)) = nearest {
                        s.selected.insert(*id);
                    }
                } else {
                    let rect = Rect::from_corners(start, end);
                    s.selected.extend(
                        on_screen
                            .iter()
                            .filter(|(_, v)| rect.contains(*v))
                            .map(|(id, _)| *id),
                    );
                }
            }
        }
    }

    match (s.drag_start, cursor) {
        (Some(start), Some(end)) if buttons.pressed(MouseButton::Left) => {
            let rect = Rect::from_corners(start, end);
            boxes.display = Display::Flex;
            boxes.left = Val::Px(rect.min.x);
            boxes.top = Val::Px(rect.min.y);
            boxes.width = Val::Px(rect.width());
            boxes.height = Val::Px(rect.height());
        }
        _ => boxes.display = Display::None,
    }
}

fn buy_input(keys: Res<ButtonInput<KeyCode>>, mut s: ResMut<Session>) {
    if s.phase != Phase::Playing {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        s.game.buy(Team::Player, Kind::Soldier);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        s.game.buy(Team::Player, Kind::Tank);
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        let all: HashSet<u32> = s
            .game
            .units
            .iter()
            .filter(|u| u.team == Team::Player)
            .map(|u| u.id)
            .collect();
        s.selected = all;
    }
}

fn simulate(time: Res<Time>, mut s: ResMut<Session>) {
    if s.phase != Phase::Playing {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let shots = s.game.step(dt);
    s.tracers.retain_mut(|t| {
        t.3 -= dt;
        t.3 > 0.0
    });
    s.tracers.extend(
        shots
            .iter()
            .map(|h| (world(h.from, 1.0), world(h.to, 1.0), h.team, 0.12)),
    );
    if s.game.winner.is_some() {
        s.phase = Phase::Over;
        s.drag_start = None;
    }
}

/// Đồng bộ thực thể 3D với danh sách quân trong mô phỏng.
fn sync_units(
    mut commands: Commands,
    s: Res<Session>,
    visuals: Res<Visuals>,
    mut views: ResMut<UnitViews>,
    mut transforms: Query<&mut Transform, Without<Camera3d>>,
) {
    // Ván mới dùng lại id từ 0 nên xóa hết hình khi ở menu.
    let in_menu = s.phase == Phase::Menu;
    let alive: HashSet<u32> = s.game.units.iter().map(|u| u.id).collect();
    views.0.retain(|id, entity| {
        let keep = !in_menu && alive.contains(id);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });
    if in_menu {
        return;
    }

    for unit in &s.game.units {
        let y = match unit.kind {
            Kind::Soldier => 0.7,
            Kind::Tank => 0.35,
        };
        let position = world(unit.pos, y);
        if let Some(&entity) = views.0.get(&unit.id) {
            if let Ok(mut transform) = transforms.get_mut(entity) {
                let delta = position - transform.translation;
                if delta.length_squared() > 0.0001 {
                    transform.rotation = Quat::from_rotation_y(delta.x.atan2(delta.z));
                }
                transform.translation = position;
            }
            continue;
        }
        let mesh = match unit.kind {
            Kind::Soldier => visuals.soldier.clone(),
            Kind::Tank => visuals.tank.clone(),
        };
        let material = visuals.team[unit.team.index()].clone();
        let entity = commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(position),
            ))
            .with_children(|parent| {
                if unit.kind == Kind::Tank {
                    parent.spawn((
                        Mesh3d(visuals.turret.clone()),
                        MeshMaterial3d(material),
                        Transform::from_xyz(0.0, 0.55, 0.2),
                    ));
                }
            })
            .id();
        views.0.insert(unit.id, entity);
    }
}

/// Vòng chọn, thanh máu và vệt đạn.
fn draw_overlays(mut gizmos: Gizmos, s: Res<Session>) {
    if s.phase == Phase::Menu {
        return;
    }
    let flat = Quat::from_rotation_x(FRAC_PI_2);
    let mut health_bar = |center: Vec3, width: f32, ratio: f32| {
        let left = center - Vec3::X * width * 0.5;
        let mid = left + Vec3::X * width * ratio.clamp(0.0, 1.0);
        gizmos.line(left, mid, Color::srgb(0.2, 1.0, 0.3));
        gizmos.line(mid, left + Vec3::X * width, Color::srgb(0.5, 0.05, 0.05));
    };
    for u in &s.game.units {
        health_bar(world(u.pos, 1.8), 1.0, u.hp / u.kind.stats().hp);
    }
    for t in [Team::Player, Team::Enemy] {
        let ratio = s.game.base_hp[t.index()] / sim::BASE_HP;
        health_bar(world(t.base_pos(), 3.2), 5.0, ratio);
    }
    for u in s.game.units.iter().filter(|u| s.selected.contains(&u.id)) {
        let ring = Isometry3d::new(world(u.pos, 0.05), flat);
        gizmos.circle(ring, 0.75, Color::srgb(1.0, 0.9, 0.2));
    }
    for (from, to, team, _) in &s.tracers {
        let color = match team {
            Team::Player => Color::srgb(0.6, 0.85, 1.0),
            Team::Enemy => Color::srgb(1.0, 0.75, 0.3),
        };
        gizmos.line(*from, *to, color);
    }
}

// Font mặc định của Bevy không có đủ dấu tiếng Việt nên chữ trong game viết không dấu.
fn update_ui(
    s: Res<Session>,
    mut hud: Single<&mut Text, (With<HudText>, Without<CenterText>)>,
    mut center: Single<&mut Text, (With<CenterText>, Without<HudText>)>,
) {
    let g = &s.game;
    hud.0 = if s.phase == Phase::Menu {
        String::new()
    } else {
        format!(
            "Tien: {}   Quan: {}/{}   Dich: {}   Thoi gian: {:.0}s\n\
             Can cu ta: {:.0}   Can cu dich: {:.0}\n\
             [Space] Linh 100  [T] Xe tang 300  [Q] Chon tat ca  [P] Tam dung",
            g.credits[0],
            g.count(Team::Player),
            sim::UNIT_CAP,
            g.count(Team::Enemy),
            g.time,
            g.base_hp[0],
            g.base_hp[1],
        )
    };
    center.0 = match s.phase {
        Phase::Menu => "COMMAND FRONTLINE\n\nPha huy can cu do, giu can cu xanh.\n\n\
                        Chuot trai: chon / keo khung    Chuot phai: di chuyen / tan cong\n\
                        WASD: camera    Cuon: thu phong\n\n\
                        Chon do kho:  [1] De   [2] Thuong   [3] Kho"
            .into(),
        Phase::Playing => String::new(),
        Phase::Paused => "TAM DUNG\n\n[P] Tiep tuc   [R] Ve menu".into(),
        Phase::Over => {
            let title = if g.winner == Some(Team::Player) {
                "CHIEN THANG!"
            } else {
                "THAT BAI"
            };
            format!("{title}\n\n[R] Choi lai")
        }
    };
}
