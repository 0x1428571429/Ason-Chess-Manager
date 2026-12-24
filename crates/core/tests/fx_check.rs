//! The shared fixtures are what section 14.3 says, and the copies under
//! `fixtures/` are what they build to (`FX_WRITE=1` makes them again).

mod fx;


use op_core::{ratings, trf, ByeType, Source, System, Tournament};

fn frozen() -> Vec<(&'static str, String)> {
    let json = |t: Tournament| serde_json::to_string(&t).unwrap() + "\n";
    let full = fx::fx02_at(9);
    let mut files = vec![
        ("FX-01.json", json(fx::fx01())),
        ("FX-02.json", json(fx::fx02())),
        ("FX-02@R9.trf", full.trf()),
        ("FX-02@R9.json", json(full)),
        ("FX-03.json", json(fx::fx03())),
        ("FX-06.json", json(fx::fx06())),
        ("FX-06b.json", json(fx::fx06b())),
        ("FX-08.json", json(fx::fx08())),
        ("FX-09.json", json(fx::fx09())),
        ("FX-13.json", json(fx::fide::swiss())),
        ("FX-13rr.json", json(fx::fide::round_robin())),
        ("FX-13de.json", json(fx::fide::nine_rounds())),
    ];
    for (name, version) in [("FX-12-2026-11.txt", "2026-11"), ("FX-12-2026-12.txt", "2026-12")] {
        files.push((name, fx::fx12(version)));
    }
    files
}

#[test]
fn the_copies_match() {
    for (name, built) in frozen() {
        let path = fx::dir().join(name);
        if std::env::var_os("FX_WRITE").is_some() {
            std::fs::write(&path, &built).unwrap();
        }
        let saved = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(saved == built, "fixtures/{name} is not what the fixture builds; run with FX_WRITE=1");
    }
}

#[test]
fn fx02_is_as_written() {
    let t = fx::fx02();
    assert_eq!((t.players.len(), t.rounds.len(), t.rounds_planned, t.system), (40, 0, 9, System::Swiss));
    for (p, n) in t.players.iter().zip(1u32..) {
        assert_eq!(p.name, format!("Player{n:02}"));
        assert_eq!(p.rating, Some(2400 - 20 * (n - 1)));
        assert_eq!(p.fide_id, Some(u64::from(8_600_000 + n)));
        assert_eq!(p.federation, "CHN");
        assert_eq!(p.birth, (2000 + n % 15).to_string());
        assert_eq!(p.sex, if n % 2 == 1 { "m" } else { "f" });
    }
    assert_eq!((t.bye_rules.half_max, t.bye_rules.half_allowed), (2, true));
    assert_eq!(t.bye_rules.pab_points, op_core::Score::Win);
    assert_eq!((t.scoring.win, t.scoring.draw, t.scoring.loss), (2, 1, 0));
    assert_eq!(fx::fx01().players.len(), 0);
}

#[test]
fn played_rounds() {
    let nine = fx::fx02_at(9);
    assert_eq!(nine.rounds.len(), 9);
    assert!(nine.rounds.iter().flat_map(|r| &r.boards).all(|b| b.result.is_some()));
    // @Rk is the first k rounds of the whole event.
    assert_eq!(fx::fx02_at(5).rounds[..], nine.rounds[..5]);
    let next = fx::fx02_at_plus(5);
    assert_eq!(next.rounds.len(), 6);
    assert!(next.rounds[5].boards.iter().all(|b| b.result.is_none()));
    assert!(trf::read(&nine.trf(), None).is_ok());
}

#[test]
fn the_other_events() {
    assert_eq!(fx::fx03().players.len(), 11);
    for (t, rounds) in [(fx::fx04(), 9), (fx::fx05(), 23)] {
        assert_eq!((t.players.len(), t.rounds_planned), (2000, rounds));
        assert!(t.players.iter().all(|p| p.rating >= Some(600)));
    }
    for (mut t, players) in [(fx::fx06(), 6), (fx::fx06b(), 10)] {
        assert_eq!((t.players.len(), t.system), (players, System::RoundRobin));
        t.pair_next_round().unwrap();
        assert_eq!(t.rounds_planned as usize, players - 1);
    }
    let zh = fx::fx08();
    let names: Vec<_> = zh.players.iter().take(5).map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["张三", "李四", "王五", "赵六", "周七"]);
    assert!(zh.players.iter().all(|p| !p.latin_name.is_empty()));
}

#[test]
fn fx09_absences() {
    let t = fx::fx09();
    assert_eq!(t.rounds.len(), 5);
    let bye = |round: usize, n: u32| t.rounds[round - 1].byes.iter().find(|b| b.player == n).map(|b| (b.kind, b.source));
    assert_eq!(bye(3, 5), Some((ByeType::Half, Source::Arbiter)));
    assert_eq!(bye(3, 7), Some((ByeType::Zero, Source::Arbiter)));
    assert_eq!(bye(1, 11), Some((ByeType::Zero, Source::LateEntry)));
    assert_eq!(bye(2, 11), Some((ByeType::Zero, Source::LateEntry)));
    assert_eq!(bye(3, 11), None);
    assert_eq!(t.players[10].entered_at_round, 3);
    assert_eq!(t.players[8].withdrawn_from_round, Some(6));
}

#[test]
fn fx11_and_fx12() {
    assert!(fx::fx11("dutch_2025_C5.input").contains("Player0001"));
    let library = |version| {
        let mut library = ratings::Library::default();
        library.add_fide(fx::fx12(version).into_bytes(), ratings::Origin::default()).unwrap();
        library
    };
    let read = |version| {
        let mut all = Vec::new();
        // Every player of FX-02, and one of the others.
        for n in 1..=41u64 {
            let id = if n <= 40 { 8_600_000 + n } else { 8_610_000 + n };
            all.push(library(version).search(&id.to_string(), ratings::RatingKind::Standard, 2).remove(0));
        }
        assert_eq!(fx::fx12(version).lines().count(), 501);
        all
    };
    let (old, new) = (read("2026-11"), read("2026-12"));
    let changed = |f: fn(&ratings::Entry) -> String| old.iter().zip(&new).filter(|(a, b)| f(a) != f(b)).count();
    assert_eq!(changed(|e| format!("{:?}", e.standard)), 3);
    assert_eq!(changed(|e| e.name.clone()), 1);
    assert_eq!((old[1].standard, old[1].federation.as_str()), (Some(2380), "CHN"));
}
