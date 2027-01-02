//! O som do computador pelo Lumen, num PipeWire separado (`room`).
#![cfg(target_os = "linux")]

use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_core::model::Playback;
use lumen_render::computer::{self, ComputerSound};
use lumen_render::mpv::{self, Api};
use lumen_render::sound::{meter, own_volume, Track};

mod room;
use room::{heard_at, near, now_ms, tone, until, Room};

#[test]
fn whole_computer_goes_through_lumen() {
    let Some(api) = mpv::api() else { return };
    let Some(room) = Room::open() else {
        eprintln!("sem PipeWire ou WirePlumber 0.5: nada a testar");
        return;
    };
    own_volume();
    tone(&room.dir);
    other_programs_go_through_lumen(&api, &room);
    crash_gives_the_sound_back(&room);
}

/// A saída padrão escolhida no sistema.
fn chosen() -> Option<String> {
    let out = Command::new("pw-metadata").args(["0", "default.configured.audio.sink"]).output().unwrap().stdout;
    let out = String::from_utf8_lossy(&out).into_owned();
    Some(out.split("\"name\":").nth(1)?.split('"').nth(1)?.to_string())
}

/// Outro programa tocando (sem a marca do Lumen).
fn program(name: &str, file: &std::path::Path, target: Option<&str>) -> Child {
    let mut c = Command::new("pw-play");
    c.env_remove("PIPEWIRE_PROPS").args(["-P", &format!("{{ application.name=\"{name}\" }}")]);
    if let Some(t) = target {
        c.args(["--target", t]);
    }
    c.arg(file).spawn().unwrap()
}

/// O maior pico numa saída durante `ms`.
fn loudest(sink: &'static str, ms: u64) -> std::thread::JoinHandle<u16> {
    std::thread::spawn(move || {
        let t0 = Instant::now();
        let mut top = 0;
        while t0.elapsed() < Duration::from_millis(ms) {
            top = top.max(heard_at(sink));
        }
        top
    })
}

/// O som do computador: cada programa vai só para as saídas dele, sem estouro e sem vazar.
fn other_programs_go_through_lumen(api: &Arc<Api>, room: &Room) {
    let wav = room.dir.join("tom.wav");
    let set = |name: &str| {
        let v = format!("{{ \"name\": \"{name}\" }}");
        assert!(Command::new("pw-metadata").args(["0", "default.configured.audio.sink", &v, "Spa:String:JSON"]).stdout(Stdio::null()).status().unwrap().success());
    };
    set("mesa");
    let mut pc = ComputerSound::open().expect("o som do computador não abriu");
    assert!(until(1000, || pc.real_default().as_deref() == Some("mesa")));
    assert_eq!(pc.outputs(), ["fora", "mesa"]);
    pc.take();
    assert!(until(2000, || chosen().as_deref() == Some(computer::SINK)));

    // O aviso só vai para "fora", baixo; o vídeo vai para a mesa. O preso na mesa também é pego.
    let legs = |n: &str| match n {
        "Video" => vec![(Some("mesa".to_string()), 100)],
        "Aviso" => vec![(Some("fora".to_string()), 50)],
        _ => vec![],
    };
    let run = |pc: &mut ComputerSound, ms| {
        until(ms, || {
            pc.apply(legs);
            meter::levels();
            pc.listen();
            std::thread::sleep(Duration::from_millis(40));
            false
        });
    };
    let church = loudest("mesa", 2500);
    let outside = loudest("fora", 2500);
    std::thread::sleep(Duration::from_millis(300));
    let mut warn = program("Aviso", &wav, None);
    run(&mut pc, 3200);
    let (church, outside) = (church.join().unwrap(), outside.join().unwrap());
    eprintln!("programa novo: {church} na mesa, {outside} fora");
    assert_eq!(church, 0, "o programa novo vazou na igreja");
    assert!(near(outside, 2_048.0), "estourou ou não chegou: {outside}");

    let mut video = program("Video", &wav, None);
    run(&mut pc, 1200);
    assert!(near(heard_at("mesa"), 16_384.0) && near(heard_at("fora"), 2_048.0));
    run(&mut pc, 300);
    let list = pc.programs(|n| if n == "Aviso" { 50 } else { 100 });
    eprintln!("programas: {list:?}");
    assert_eq!(list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Aviso", "Video"]);
    assert!((0.85..0.95).contains(&list[1].level) && list[0].level < list[1].level);
    let _ = (video.kill(), video.wait());

    // A janela capturada entrou no telão e saiu: na mesa o som sobe e desce; fora, nunca para.
    let mut live = program("Live", &wav, None);
    let follow = |pc: &mut ComputerSound, from: u8, to: u8| {
        for i in 0..=10u8 {
            let v = (i32::from(from) + (i32::from(to) - i32::from(from)) * i32::from(i) / 10) as u8;
            pc.apply(|n| if n == "Live" { vec![(Some("fora".into()), 100), (Some("mesa".into()), v)] } else { legs(n) });
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    follow(&mut pc, 0, 0);
    follow(&mut pc, 0, 0);
    let hidden = (heard_at("mesa"), heard_at("fora"));
    follow(&mut pc, 0, 100);
    let shown = heard_at("mesa");
    follow(&mut pc, 100, 0);
    std::thread::sleep(Duration::from_millis(200));
    let gone = (heard_at("mesa"), heard_at("fora"));
    eprintln!("janela capturada: {hidden:?} fora do telão, {shown} no telão, {gone:?} depois");
    assert!(hidden.0 == 0 && gone.0 == 0, "vazou na mesa com a janela fora do telão");
    assert!(near(shown, 16_384.0) && hidden.1 > 10_000 && gone.1 > 10_000);
    let _ = (live.kill(), live.wait());

    let mut stuck = program("Preso", &wav, Some("mesa"));
    run(&mut pc, 1800);
    assert_eq!(heard_at("mesa"), 0, "o programa preso à mesa não passou pelo Lumen");

    // O som do Lumen vai direto à mesa e não aparece como programa.
    let mut own = Track::new(api.clone(), Some("pipewire/mesa")).unwrap();
    let pb = Playback { playing: true, position_ms: 0, at_ms: now_ms(), volume: 100, ..Default::default() };
    until(900, || {
        own.follow(&wav.to_string_lossy(), false, &pb, 30_000, now_ms());
        pc.apply(legs);
        false
    });
    assert!(heard_at("mesa") > 10_000);
    assert!(pc.programs(|_| 100).iter().all(|p| ["Aviso", "Preso"].contains(&p.name.as_str())), "{:?}", pc.programs(|_| 100));
    drop(own);

    // Trocou a saída nas configurações do sistema: vira a caixa padrão, e o Lumen continua no meio.
    set("fora");
    run(&mut pc, 800);
    assert_eq!((chosen().as_deref(), pc.real_default().as_deref()), (Some(computer::SINK), Some("fora")));

    drop(pc);
    assert_eq!(chosen().as_deref(), Some("fora"), "a saída padrão não voltou");
    assert!(until(2000, || !String::from_utf8_lossy(&Command::new("pw-dump").output().unwrap().stdout).contains("lumen_prog")));
    std::thread::sleep(Duration::from_millis(500));
    assert!(heard_at("fora") > 10_000, "os programas não voltaram a tocar direto");
    let _ = (warn.kill(), warn.wait(), stuck.kill(), stuck.wait());
}

/// O Lumen caiu (morto na hora, sem fechar nada): o som do computador volta ao que era.
fn crash_gives_the_sound_back(room: &Room) {
    let mut me = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "crash_helper", "--nocapture"])
        .env("LUMEN_TEST_CRASH", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    assert!(until(8000, || chosen().as_deref() == Some(computer::SINK)), "o ajudante não assumiu o som");
    let mut p = program("Aviso", &room.dir.join("tom.wav"), None);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(heard_at("fora"), 0);
    let _ = (me.kill(), me.wait());
    assert!(until(2000, || chosen().as_deref() == Some("fora")), "a saída padrão não voltou: {:?}", chosen());
    std::thread::sleep(Duration::from_millis(600));
    assert!(heard_at("fora") > 10_000, "depois da queda, o programa ficou sem som");
    let _ = (p.kill(), p.wait());
}

/// Não é um teste: é o "Lumen" que o `crash_gives_the_sound_back` derruba.
#[test]
#[ignore]
fn crash_helper() {
    if std::env::var_os("LUMEN_TEST_CRASH").is_none() {
        return;
    }
    let mut pc = ComputerSound::open().unwrap();
    pc.take();
    loop {
        pc.apply(|_| vec![]);
        std::thread::sleep(Duration::from_millis(50));
    }
}
