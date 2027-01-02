//! O sistema de som não pode deixar o Lumen no mudo. O PipeWire guarda o mudo por tipo de som
//! (vídeo, música) e o aplica em quem abrir depois; já calou o vídeo no meio de uma reunião.
//!
//! O teste abre um PipeWire só dele, com uma saída de mentira: não toca nada e não encosta no som
//! do computador. Sem o PipeWire, o WirePlumber 0.5 ou a libmpv, não há o que testar.
#![cfg(target_os = "linux")]

use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use lumen_core::model::Playback;
use lumen_render::mpv::{self, Api, Player, PlayerOptions};
use lumen_render::route::BrowserRoute;
use lumen_render::sound::{meter, own_volume, Follow, Lead, Track, BROWSER_SINK};

mod room;
use room::{heard_at, near, now_ms, tone, until, Room};

/// O som do Lumen como o sistema o vê: número, mudo e volume.
fn stream() -> Option<(u64, bool, f64)> {
    let out = Command::new("pw-dump").output().unwrap().stdout;
    let all: Vec<serde_json::Value> = serde_json::from_slice(&out).unwrap_or_default();
    all.iter().find(|o| o["info"]["props"]["media.class"] == "Stream/Output/Audio").and_then(|o| {
        let p = o["info"]["params"]["Props"].as_array()?.iter().find(|p| p["mute"].is_boolean())?;
        Some((o["id"].as_u64()?, p["mute"].as_bool()?, p["channelVolumes"][0].as_f64()?))
    })
}

/// Alguém de fora põe o som do Lumen no mudo.
fn mute_from_outside() {
    let (id, ..) = stream().expect("o Lumen devia estar tocando");
    let ok = Command::new("wpctl").args(["set-mute", &id.to_string(), "1"]).status().unwrap().success();
    assert!(ok && until(1000, || stream().is_some_and(|s| s.1)), "o mudo de fora não pegou");
}

fn player(api: &Arc<Api>, video: bool) -> Player {
    // Só pelo PipeWire: sem ele, nada de procurar outra saída (seria a do computador).
    let opts = PlayerOptions { audio: true, hwdec: false, video, device: Some("pipewire".into()) };
    let mut p = Player::new(api.clone(), &opts).unwrap();
    let src = if video { "av://lavfi:testsrc=s=320x180:r=25[out0];sine=f=440[out1]" } else { "av://lavfi:sine=f=440" };
    p.load(src, false).unwrap();
    p
}

#[test]
fn system_never_keeps_lumen_muted() {
    let Some(api) = mpv::api() else { return };
    let Some(_room) = Room::open() else {
        eprintln!("sem PipeWire ou WirePlumber 0.5: nada a testar");
        return;
    };

    // 1. No mudo no meio do vídeo ou da música: o Lumen tira, quantas vezes for preciso.
    for video in [true, false] {
        let what = if video { "vídeo" } else { "música" };
        let mut p = player(&api, video);
        let mut follow = Follow::default();
        let pb = Playback { playing: true, position_ms: 0, at_ms: now_ms(), ..Default::default() };
        let mut play = |p: &mut Player, ms: u64| {
            until(ms, || {
                if video {
                    p.render((320, 180));
                } else {
                    p.drain_events();
                }
                follow.apply(p, &pb, false, 0, true, now_ms());
                false
            });
        };
        play(&mut p, 1000);
        for turn in 1..=3 {
            mute_from_outside();
            play(&mut p, 1000);
            assert_eq!(stream().map(|s| s.1), Some(false), "{what}: continuou no mudo na {turn}ª vez");
        }
    }

    // 2. O sistema guarda o mudo e o volume baixo de um e os aplica no próximo.
    let start = |video: bool| {
        let p = player(&api, video);
        assert!(until(3000, || stream().is_some()), "o player não abriu o som");
        std::thread::sleep(Duration::from_millis(300));
        p
    };
    for video in [true, false] {
        let p = start(video);
        mute_from_outside();
        let id = stream().unwrap().0.to_string();
        Command::new("wpctl").args(["set-volume", &id, "0.5"]).status().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        drop(p);
        assert!(until(2000, || stream().is_none()));
    }
    let p = start(true);
    assert_eq!(stream().map(|s| s.1), Some(true), "o sistema não guardou o mudo: o teste não prova nada");
    drop(p);
    assert!(until(2000, || stream().is_none()));

    // Com o som próprio, o Lumen já abre com som e no volume dele.
    own_volume();
    for video in [true, false] {
        let p = start(video);
        let (_, muted, volume) = stream().unwrap();
        assert!(!muted && volume > 0.99, "abriu com o mudo ou o volume guardado: {muted} {volume}");
        drop(p);
        assert!(until(2000, || stream().is_none()));
    }

    // 3. O Visualizar (`preview.rs`) nasce sem abrir saída nenhuma; o som entra e sai tocando.
    let opts = PlayerOptions { audio: false, hwdec: false, video: true, device: Some("pipewire".into()) };
    let mut p = Player::new(api.clone(), &opts).unwrap();
    p.load("av://lavfi:testsrc=s=320x180:r=25[out0];sine=f=440[out1]", false).unwrap();
    let mut drawn = false;
    let heard = until(1500, || {
        drawn |= p.render((320, 180));
        stream().is_some()
    });
    assert!(drawn && !heard, "a prévia sem saída do técnico não pode tocar");
    for on in [true, false] {
        p.set("aid", if on { "auto" } else { "no" });
        let ok = until(3000, || {
            p.render((320, 180));
            stream().is_some() == on
        });
        assert!(ok, "som do técnico: {on}");
    }
    drop(p);
    assert!(until(2000, || stream().is_none()));

    two_outputs_play_together(&api, &_room);
    browser_reaches_every_output(&_room);
}

/// A mesma música em duas saídas: juntas (sem eco), cada uma no volume dela, e medida.
fn two_outputs_play_together(api: &Arc<Api>, room: &Room) {
    static LEAD: Lead = Lead::new();
    let file = tone(&room.dir);
    let mut a = Track::new(api.clone(), Some("pipewire/mesa")).unwrap();
    a.lead(meter::MUSIC, &LEAD);
    let pb = Playback { playing: true, position_ms: 0, at_ms: now_ms(), volume: 100, ..Default::default() };
    until(600, || {
        a.follow(&file, false, &pb, 30_000, now_ms());
        false
    });
    // A segunda entra com a música já tocando.
    let mut b = Track::new(api.clone(), Some("pipewire/fora")).unwrap();
    b.set_gain(0.5);
    let mut apart = f64::MAX;
    let mut level = 0.0f32;
    let mut go = |ms| {
        until(ms, || {
            a.follow(&file, false, &pb, 30_000, now_ms());
            b.follow(&file, false, &pb, 30_000, now_ms());
            b.chase(&LEAD, true, None);
            level = level.max(meter::levels()[meter::MUSIC]);
            if let (Some(x), Some(y)) = (a.heard(), b.heard()) {
                apart = x - y;
            }
            false
        });
    };
    go(7000);
    let (inside, outside) = std::thread::scope(|s| {
        let h = s.spawn(|| (heard_at("mesa"), heard_at("fora")));
        go(3500);
        h.join().unwrap()
    });
    eprintln!("duas saídas: {:.1} ms de diferença; picos {inside} e {outside}; medidor {level:.2}", apart * 1000.0);
    assert!(apart.abs() < 0.03, "as saídas não tocam juntas: {apart}");
    assert!(near(inside, 16_384.0) && near(outside, 2_048.0), "volume de cada saída: {inside} {outside}");
    assert!((0.85..0.95).contains(&level), "o medidor devia marcar -6 dB: {level}");

    // O limitador entra com a música tocando: o tom de -6 dB não passa de -12 dB.
    mpv::set_limit(12);
    let mut level = 0.0f32;
    let mut go = |ms, level: &mut f32| {
        *level = 0.0;
        let t = std::time::Instant::now();
        until(ms, || {
            a.follow(&file, false, &pb, 30_000, now_ms());
            let l = meter::levels()[meter::MUSIC];
            if t.elapsed() > Duration::from_millis(700) {
                *level = level.max(l);
            }
            false
        });
    };
    go(1500, &mut level);
    let held = std::thread::scope(|s| {
        let h = s.spawn(|| heard_at("mesa"));
        go(3000, &mut level);
        h.join().unwrap()
    });
    mpv::set_limit(0);
    eprintln!("com o limitador: pico {held}; medidor {level:.2}");
    assert!(near(held, 8_231.0), "o limitador não segurou: {held}");
    assert!((0.77..0.83).contains(&level), "o medidor devia marcar -12 dB: {level}");
}

/// O som do navegador: uma saída de mentira que chega às escolhidas, cada uma no volume dela.
fn browser_reaches_every_output(room: &Room) {
    let mut r = BrowserRoute::open().expect("a saída do navegador não abriu");
    let mut page = Command::new("pw-play").args(["--target", BROWSER_SINK]).arg(room.dir.join("tom.wav")).spawn().unwrap();
    let wait = |r: &mut BrowserRoute, legs: &[(Option<String>, u8)], ms| {
        until(ms, || {
            r.apply(legs);
            meter::levels();
            r.listen();
            false
        });
    };
    let (mesa, fora) = (Some("mesa".to_string()), Some("fora".to_string()));
    wait(&mut r, &[(mesa.clone(), 100), (fora.clone(), 50)], 2600);
    assert!(!r.settling());
    let (inside, outside) = (heard_at("mesa"), heard_at("fora"));
    wait(&mut r, &[(mesa.clone(), 100), (fora.clone(), 100)], 300);
    let level = meter::levels()[meter::BROWSER];
    eprintln!("navegador: picos {inside} e {outside}; medidor {level:.2}");
    assert!(near(inside, 16_384.0) && near(outside, 2_048.0), "volume de cada saída: {inside} {outside}");
    assert!((0.85..0.95).contains(&level), "medidor do navegador: {level}");
    // Mudou o volume e tirou uma saída, com a página tocando.
    assert!(near(heard_at("fora"), 16_384.0));
    wait(&mut r, &[(fora, 100)], 300);
    assert_eq!(heard_at("mesa"), 0, "a saída tirada continuou tocando");
    let _ = page.kill();
    let _ = page.wait();
    drop(r);
    let left = || String::from_utf8_lossy(&Command::new("pw-dump").output().unwrap().stdout).contains("lumen_nav");
    assert!(until(2000, || !left()), "sobrou uma saída do Lumen no sistema");
}
